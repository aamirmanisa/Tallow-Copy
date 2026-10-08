# Tallow Research — Privacy & Metadata-Resistance (Traffic-Analysis Defense)

**Agent:** agent04 · **Date:** 2026-08-15 · **Scope:** Defensive/privacy research
**Goal:** Enumerate every way user behavior leaks from Tallow **even when payload encryption is perfect**, and give a concrete defensive design per vector with quantified privacy-vs-latency-vs-bandwidth tradeoffs. This is the companion to `agent01_anonymity_networks.md` (which surveyed *networks*); this report is **Tallow-internal** — component-by-component metadata surface.

**Working premise (explicit):** Encryption alone is insufficient. AES/TLS hide *content*, not *behavior*. A passive on-path observer (ISP, the egress proxy itself, a WAF, a hostile exit) still sees: *when* packets leave, *how big* they are, *how long* connections live, *which* destinations are hit and in what *sequence*, *which* relay/IP each request uses, and *whose* ClientHello / TCP stack / browser profile is on the wire. TLS/ECH do not stop destination correlation, website fingerprinting, or inter-request profiling. This report treats all of those as first-class leaks.

**Method:** Tallow state verified by direct source inspection (file:fn cited below). External facts (Tor padding spec, WTF-PAD, JA3/JA4, Tor Browser fingerprinting) confirmed against primary sources at the end (§9).

---

## 0. Executive Summary (Tallow-specific)

Tallow is a **metadata-rich scraping/browser client whose defenses are IP-hiding-only**. The proxy/Tor stack (ProxyPool, TorPool, proxy_intelligence) is real and good at *rotating source IPs*; the stealth stack (TLS impersonation, HTTP/2 SETTINGS, JS evasion, behavior sim) is real and good at *evading bot detection*. But **neither protects the on-wire metadata a passive adversary needs to correlate you**, and — critically — several defenses that *would* help are **written but not wired**:

- The only real traffic-analysis primitive, `TrafficShaper` (fixed-size padding + constant-rate shaping + dummy/cover packets) in `crates/tallow-net/src/privacy/traffic_analysis.rs`, has **zero production call sites**.
- The **TCP fingerprint** (`network_stealth.rs::apply_tcp_profile`: TTL, TCP Fast Open) is defined but **never called** outside tests.
- The HTTP/2 fingerprint module (`http2_fingerprint.rs`) is **feature-gated OFF by default**; the live default HTTP path is HTTP/1.1 ureq/wreq.
- **`select_proxy_for_domain` deletes the sticky session on every call** (`antibot.rs:405`), so per-domain stickiness — the thing that *prevents* cross-domain correlation — is broken in that path.
- **Tor-mode applies a Firefox/Tor-Browser JS fingerprint to a Chromium engine** (`tor_stealth.rs` + Chromium default backend), so the *TLS* and *TCP* fingerprints on the wire say "Chromium," while the JS says "Firefox ESR" — an internal contradiction a WAF can flag.
- **Persistent state and telemetry are shared across campaigns**: one `request_queue` global (campaign-keyed only if the caller passes one), a shared SQLite session/EventStore/CheckpointStore, and full URL+size+duration tracing (`browser/trace.rs`) — all cross-linkable to reconstruct a connection graph and attribute behavior across runs.

**Verdict:** On a 0→5 metadata-resistance scale, Tallow is at **≈1.5**. IP hiding ≈ 5; on-wire size/timing ≈ 0.5 (primitive exists, unwired); destination-correlation / connection-graph defense ≈ 1 (some Tor isolation, broken stickiness); fingerprint normalization ≈ 2.5 (strong TLS impersonation, but Tor mismatch + TCP unwired); identifiers/logging/persistent-state compartmentation ≈ 2. The report's top-5 fixes (§7) are the highest value-per-cost path to ≈4 without building a mixnet.

---

## 1. Threat Model & Adversary Classes

| Adversary | What they see | Practical threat to Tallow | Defeated by |
|---|---|---|---|
| **Egress proxy operator** (residential/datacenter gateway) | full plaintext + timing + sizes + destination + your IP | THE biggest — every scraped site is routed through them | end-to-end encryption you control (§5.10), route diversity, per-job isolation |
| **Passive on-path observer** (ISP, transit, Tor exit) | packet timing, sizes, connection durations, SNI (pre-ECH), DNS (pre-socks5h) | website fingerprinting (WF), connection-graph reconstruction | padding, constant-rate shaping, cover traffic, remote DNS, ECH (§5.1–5.5) |
| **Target website / WAF** (Akamai, DataDome, PX) | TLS/JA4, HTTP/2 SETTINGS, TCP stack, JS fingerprint, request inter-arrival | detects automation → blocks; correlates all requests from "one thing" | fingerprint normalization + behavior morphing (§5.7–5.9) — Tallow is already strong here |
| **Global passive adversary (GPA)** | entry+exit of every hop | defeats Tor-class low-latency via timing correlation | only real mixing/cover traffic (Loopix) — out of scope for a scraper, noted in §5.4 |
| **Local operator (you/analyst)** | disk state: logs, traces, session DBs, telemetry | inadvertent de-anonymization of *your own* campaigns | metadata minimization + compartmentation (§5.11–5.13) |

The report is scoped to the rows Tallow can realistically move: egress-operator and on-path-observer leaks (size/timing/DNS/correlation) and the local forensic/metadata surface (logs/state/telemetry/identifiers). GPA-grade mixing is flagged but treated as out-of-budget.

---

## 2. The Metadata-Leak Inventory (component → leak → status)

| # | Leak vector | Tallow component that exposes it | Protected today? | Key evidence |
|---|---|---|---|---|
| L1 | **Packet timing / request inter-arrival** | `traffic_morph.rs` (`human_delay`, Weibull, `ConstantRateScheduler`, `RequestScheduler`), `warmup.rs`, `stealth_v3.rs` | **PARTIAL (anti-bot only, not TA)** | Human-realistic Weibull pacing exists for navigation; no cover traffic, no exponential-mixing jitter for sensitive ops |
| L2 | **Packet size / payload length** | `crates/tallow-net/src/privacy/traffic_analysis.rs` `TrafficShaper`; `traffic_morph::generate_padding` | **PRIMITIVE EXISTS, UNWIRED** | `TrafficShaper` has no production call site; `generate_padding` is for bot-realism, not length-hiding |
| L3 | **Connection duration / lifetime** | browser connections via Chrome (long-lived), `stealth_http.rs` (wreq one-shot), proxy sticky sessions | **NO** | no lifetime normalization or reuse policy |
| L4 | **Destination correlation / connection graph** | `antibot.rs::execute_request`/`select_proxy_for_domain`, `pool.rs::resolve_proxy`, `TorPool::isolate`, shared browser context | **WEAK** | sticky bug (`antibot.rs:405`); one context visits many domains; cross-domain correlation possible |
| L5 | **DNS queries** | `crates/tallow-net/src/privacy/socks5.rs` (`Socks5Connector`), `privacy/doh.rs`, `process.rs` (Chrome flags), `http.rs::detect_proxy_url` | **MOSTLY GOOD** | socks5h remote DNS, env-var scrub, `fetch()` honors proxy now; residual local-resolve + IPv6 paths |
| L6 | **Relay / circuit selection pattern** | `proxy.rs` ProxyPool (sticky/health/tiers), `proxy_intelligence.rs`, `tor/pool.rs` (`TorPool`, `RotationPolicy`), `select_best`/`select_egress_for_domain` | **IP-hiding GOOD; guard/correlation defense NO** | no guard-pinning; per-request rotation not the default; NEWNYM 10s cap |
| L7 | **TLS fingerprint (ClientHello / JA3/JA4)** | `stdlib/stealth_http.rs` (wreq/BoringSSL emulation), `http2_fingerprint.rs`, `tls_profile.rs` | **STRONG w/ one fatal gap** | Chrome emulation real & on by default; but **Tor uses a Chromium TLS against a Firefox JS profile**; HTTP/2 fingerprint feature OFF by default |
| L8 | **OS / application fingerprint** | `network_stealth.rs` `apply_tcp_profile` (TTL/TFO), `StealthProfile` (UA/platform/WebGL/canvas/fonts/TZ/concurrency), `process.rs` flags | **PARTIAL** | **TCP fingerprint never called**; Tor-Browser profile on Chromium engine; fonts/WebGL not rasterization-level |
| L9 | **Logging** | `browser/trace.rs` `TraceRecorder` (full URLs, sizes, durations to ZIP), `privacy_pass.rs` (compile-time only) | **WEAK** | trace records full destination + timing metadata on disk; privacy_pass only blocks `private`/`secret` *types*, not URLs |
| L10 | **Identifiers** | `browser/session.rs` `BrowserSession` (`persona_seed`, `fingerprint_id`, `proxy_geo`, `timezone`, `campaign_id`), `cookie_farm.rs`, temp dirs `tallow-chrome-{port}` | **PARTIAL** | `persona_seed` is a **stable cross-session identity**; temp-dir naming identifies Tallow |
| L11 | **Persistent state** | `browser/session.rs` (PQC-encrypted SQLite), shared session DB + `request_queue` global + EventStore/CheckpointStore | **PARTIAL (encrypted but correlated)** | "PQC" is unauthenticated SHA-256 keystream XOR, not AEAD; shared DBs → cross-campaign correlation |
| L12 | **Telemetry** | `agent_observability.rs` (OTel spans, `EventStore`, `CheckpointStore` with `agent_id`/`trace_id`), `otel_pass.rs` (lint only) | **PARTIAL (raw, correlated)** | traces persist `agent_id`+`trace_id`+payload; no local-only aggregation, no redaction, no hashing |
| L13 | **SNI / plaintext handshake fields** | `dpi_bypass.rs` (`EchConfig`, `fetch_ech_via_dns/doh`), `stealth_http.rs` | **EXISTS, UNWIRED** | ECH config machinery present but not on the live HTTP path |

---

## 3. Verified Codebase Facts (fresh inspection, file:fn)

These supersede any stale skill/report claims. All confirmed by reading the source in this run.

1. **Traffic-analysis primitive exists but is dead.** `TrafficShaper` in `crates/tallow-net/src/privacy/traffic_analysis.rs` implements fixed-size packet padding (`pad_packet`, `:71`), constant-rate window shaping (`shape`, `:44`), and cover-traffic dummy packets (`dummy_packet`, `:109`). A `rg` of `src/` finds **no production caller**. It is the single cheapest high-value asset to activate.
2. **`fetch()` now honors proxy + stealth.** `interp.rs:3345` (`"fetch"` arm) calls `crate::stdlib::http::unified_get` (`http.rs:420`), which routes through `stealth_http` (wreq/BoringSSL) *and* `detect_proxy_url()` (`http.rs:64`, reads `TALLOW_PROXY`/`TALLOW_TOR`). The old "barebones fetch, no proxy" gap is **fixed**.
3. **Per-request egress relaunch is now real but coarse.** `antibot.rs::execute_request` Step 2b (`:523–547`) relaunches the browser on the selected proxy when it differs from the active one — a genuine per-domain egress switch. **But**: `select_proxy_for_domain` **removes the sticky session first** (`antibot.rs:405`, `self.proxy_pool.sticky.remove(domain)`), so stickiness is defeated and every request re-selects, and the relaunch is a full browser restart (~seconds). `_proxy_tier` is still discarded (`:521`).
4. **Tor stream isolation exists (`TorPool::isolate`, `pool.rs:162`) but is not wired into the live browser navigation path.** The `.tl` builtins (`interp.rs:8182–8350`: `TorPool.new/fresh_circuit/attach_browser/...`) are live and bridged to real tor daemons, but `execute_request` does not consult the TorPool per domain; the CLI `--tor` still hardcodes `socks5://127.0.0.1:9050` (`main.rs:5716`).
5. **TCP fingerprint is defined but never applied.** `network_stealth.rs::apply_tcp_profile` (`:66`, sets TTL via `setsockopt(IPPROTO_IP, IP_TTL)` and TCP Fast Open `:79`) has **no callers** outside `#[cfg(test)]`. The OS-level fingerprint on every wire connection is whatever the OS defaults are.
6. **HTTP/2 fingerprint is feature-gated OFF.** `http2_fingerprint.rs` is real (Chrome/Firefox/Safari SETTINGS, wire-order, pseudo-header order, JA4-style string at `:223`, real `h2` client `send_request_h2` `:400`) but behind the `http2-fingerprint` cargo feature, **off by default** (`Cargo.toml:213`). Live default HTTP is HTTP/1.1.
7. **TLS impersonation is real and on by default.** `stealth_http.rs` maps `TALLOW_TLS_PROFILE` → wreq `Emulation` (Chrome136 default). Under `stealth-http` (default), this is the live path.
8. **Tor fingerprint is a Firefox ESR profile on a Chromium engine.** `tor_stealth.rs::tor_browser_profile()` (`:17`) sets a Firefox/128.0 UA + WebGL-blocked + UTC + concurrency=2, applied via `adjust_stealth_for_tor`. But `BrowserBackend::default()` is `Chromium` (`process.rs:183`) and Camoufox/Firefox is opt-in. Result: JS says Firefox ESR, TLS/JA4 says Chromium, TCP says Linux/Chrome. **Internally inconsistent on the wire.**
9. **DNS posture is mostly clean but not uniform.** `Socks5Connector::connect_hostname` gives remote-DNS (socks5h); `process.rs` scrubs proxy env vars (`:322–333`) and Chrome `--proxy-server=socks5` does remote DNS; `--proxy-bypass-list=localhost;127.0.0.1` (`:338`). Residual: `Socks5Connector::connect(SocketAddr)` resolves locally if used; IPv6 leak via `happy_eyeballs_connect` is mitigated only where callers use the v4-only variant (`happy_eyeballs_connect_v4`, `:201`); DoH (`doh.rs`) is not on every path.
10. **Persistent identity is cross-linkable.** `BrowserSession` carries a **stable `persona_seed`** plus `fingerprint_id`, `proxy_geo`, `timezone`, `campaign_id` (`session.rs:296–335`) — a coherence identity that *re-links sessions across runs by design*. `request_queue` global is campaign-keyed only if the caller passes a campaign (`request_queue.rs:7–15`); the SQLite session DB, `EventStore`, and `CheckpointStore` are shared. The "PQC" session encryption (`encrypt_session_data`, `:437`) is an **unauthenticated SHA-256-keystream CTR-XOR** — not a real AEAD.
11. **Trace recorder captures full browsing metadata.** `browser/trace.rs` `TraceRecorder::record_network_event` (`:165`) persists every request URL, method, status, MIME type, and size to `network.jsonl` in a ZIP (`save_to_zip`, `:196`). A forensic goldmine when enabled.
12. **No runtime URL redaction.** `privacy_pass.rs` is a compile-time linter that only blocks passing `private`/`secret` *typed* values to `print`/`log`/I/O sinks (`:160`, `:475`). Destination URLs are ordinary strings and flow into logs/traces/telemetry unredacted.

---

## 4. Per-Vector Analysis + Defensive Design

For each vector: **component → leak → current protection → concrete defense → quantified tradeoff.**

### 4.1 Packet timing (request inter-arrival)

- **Component:** `traffic_morph.rs` (`human_delay_with_session_persona`, `ConstantRateScheduler`, `RequestScheduler`), `warmup.rs`, `stealth_v3.rs`.
- **Leak:** A passive observer or the egress proxy sees *when* requests fire. A burst of near-identical inter-arrival times across many requests is a bot signature AND a fingerprint of "this is one coordinated crawl." Even human-Weibull pacing is learnable by a WF classifier.
- **Current protection:** Strong for **anti-bot realism** (Weibull shape 0.7–0.9, time-of-day multiplier, session familiarity speedup, reading pauses / rapid-click bursts — `traffic_morph.rs:361–449`). **Zero protection against traffic analysis** — no cover traffic on idle channels, no per-request exponential jitter for sensitive jobs.
- **Defense (timing obfuscation + cover traffic):**
  1. **Cover traffic on idle:** on any long-lived egress connection (proxy/Tor), send indistinguishable dummy requests/keepalives so "no request" ≠ "idle." Reuse `TrafficShaper::dummy_packet` (`traffic_analysis.rs:109`). Default OFF for cheap jobs, ON for flagged-sensitive jobs.
  2. **Configurable exponential (Poisson) inter-request jitter** for high-sensitivity lookups, added *on top of* the human Weibull so timing becomes unlinkable even under a GPA. Loopix-style (exponential per-hop delay) but as a dial, not the default.
- **Tradeoff:** cover traffic burns bandwidth proportional to duty cycle; a 50% dummy duty cycle ≈ **2× bandwidth, ~0 added latency** but more requests/day → anti-bot volume risk. Exponential jitter adds **seconds of latency per request** (unacceptable for browsing; fine for batch/back-end). The human-Weibull layer is ~free and should stay.

### 4.2 Packet size / payload length

- **Component:** `traffic_analysis.rs` `TrafficShaper` (unwired); `traffic_morph::generate_padding` (`:456`, adds Chrome-like Gaussian header padding — anti-bot realism, not length-hiding).
- **Leak:** Request/response byte lengths are observable. A scrape hitting the same tiny endpoints at the same sizes is distinguishable from a human browsing session. Length patterns enable **website fingerprinting** even over HTTPS.
- **Current protection:** None on the wire — `TrafficShaper` is dead code.
- **Defense (padding to fixed envelope):**
  1. **Fixed-size envelope framing per connection** (Tor-cell / Sphinx-garlic style): pad every HTTP request + response to a small set of fixed sizes (e.g., 512/1024/4096 B) so length reveals little. Wire `TrafficShaper::pad_packet` into the `stealth_http` send/receive path and the browser network layer.
  2. **Amortized bundling (garlic-style):** pack many tiny requests into one fixed envelope (I2P garlic idea from agent01 §4.7) — hides count, hides individual lengths, and *amortizes per-request overhead* (a rare defense that can be a slight *speed* win).
- **Tradeoff:** padding to a fixed envelope inflates small requests hugely (a 200 B GET padded to 4 KB = **20× request bandwidth**). Bucket by common sizes (1–2 KB typical) to keep overhead ~2–4× on light loads; bundling partially recovers efficiency. **Bandwidth cost is the dominant tradeoff of all size-hiding.**

### 4.3 Connection duration & reuse

- **Component:** browser processes (long-lived Chrome), `stealth_http` (wreq one-request-per-client), proxy sticky sessions.
- **Leak:** Connection lifetime and keep-alive behavior are fingerprintable. A connection that opens, fires one request, and dies is a bot signature; a proxy TCP session pinned for minutes reveals the "session" of your crawl.
- **Current protection:** None (no lifetime normalization; `stealth_http` builds a fresh wreq client per call).
- **Defense (connection-unlinkability):**
  1. **Randomized connection lifetime** — bound a browser context / proxy session lifetime to a distribution (e.g., 30–300 s) and rotate, rather than "until the job is done."
  2. **Connection reuse policy:** for HTTP-first, reuse a pooled connection for N requests with a random cap (mimics keep-alive) instead of one-shot.
  3. **Context-per-domain:** don't let one browser context visit many unrelated domains on one proxy session (ties to §4.4).
- **Tradeoff:** shorter lifetimes = more connection setups = **+latency (TLS/SOCKS handshake each)** and more TCP fingerprints seen; longer = more correlation surface. Balance ~tens of seconds.

### 4.4 Destination correlation & connection graph

- **Component:** `antibot.rs::execute_request`/`select_proxy_for_domain`, `pool.rs::resolve_proxy`, `TorPool::isolate`.
- **Leak:** This is the **most important** leak. Even with perfect IP rotation, if requests to domain A, B, and C all come from the same browser context / same proxy session / same Tor circuit, an observer reconstructs the **connection graph** — "the same operator looked at A then B then C." This links your scraping targets into one campaign.
- **Current protection:** Tor stream isolation exists (`TorPool::isolate`) but is not the live path. `select_proxy_for_domain` deletes stickiness each call (`:405`) so per-domain egress is not stable. The relaunch path (§3.3) is coarse (full browser restart).
- **Defense (route rotation + connection unlinkability):**
  1. **Per-domain circuit/context isolation:** each *distinct destination* gets its own isolated egress (own Tor circuit via `isolate`, own browser context via `create_browser_context_with_proxy` `cdp.rs:848`, own proxy session). Never reuse a circuit/context across different domains.
  2. **Fix the sticky bug** (`antibot.rs:405`): don't `sticky.remove(domain)` on every call; use `ProxyPool::select_egress_for_domain` (`proxy.rs:325`) which reuses sticky correctly.
  3. **Circuit budget** via `RotationPolicy::PerBatch(n)` (agent01 §4.1) to bound NEWNYM's 10 s rate limit.
- **Tradeoff:** per-domain isolation multiplies connection setup (Tor circuit build ~1–3 s each) and burns more IPs/bandwidth. **This is the single highest-value metadata fix for the connection-graph leak.** Cost is latency per new domain + proxy IP consumption.

### 4.5 DNS

- **Component:** `socks5.rs` `Socks5Connector`, `doh.rs` `DohResolver`, `process.rs` flags, `http.rs::detect_proxy_url`.
- **Leak:** If any path resolves a hostname via the local resolver, the ISP/observer learns every destination — even though the payload is proxied. This defeats IP-hiding entirely.
- **Current protection:** **Mostly clean.** socks5h remote DNS; Chrome `--proxy-server=socks5` remote DNS; env vars scrubbed; `fetch()` now honors proxy.
- **Defense (close residual paths):**
  1. **Force `connect_hostname` everywhere** (never `connect(SocketAddr)` which resolves locally — `socks5.rs:174`).
  2. **v4-only when proxied** — call `happy_eyeballs_connect_v4` (`network_stealth.rs:201`) at every socket site so the dual-stack race can't divert around the proxy.
  3. **DoH through the selected provider** for any path that must resolve locally (make `DohResolver` route over the proxy/DoH of choice, not system DNS).
- **Tradeoff:** remote DNS adds a round-trip (socks5h resolves at exit, ~+10–100 ms); DoH adds a TLS handshake. Negligible vs. the de-anonymization it prevents. **Lowest cost / highest value fix.**

### 4.6 Relay / circuit selection pattern

- **Component:** `proxy.rs` ProxyPool, `proxy_intelligence.rs`, `tor/pool.rs`.
- **Leak:** *Which* relay/IP you use and *how often you change it* is visible to a cooperative observer (e.g., the exit). Without guard-pinning, an adversary running many relays can watch the first hop you always pick; without a circuit budget, excessive NEWNYM is itself a signature.
- **Current protection:** Good at rotating IPs and tiering by reputation (proxy_intelligence ASN DB + IPQS/ipinfo). **No guard-pinning** (first hop is not sticky → adversary can observe a changing set of first-hop choices), **no per-request circuit budget wired** (RotationPolicy exists but is not driving live nav).
- **Defense:**
  1. **Guard-pinning** (Tor prop 291 / vanguards): pin the first-hop relay (and for high sensitivity, a middle guard) per identity for a long period so the first hop is stable and Sybil-profiling is bounded.
  2. **Circuit budget per domain** (`PerBatch(n)`), so you don't over-rotate (cheap fingerprint) or under-rotate (reuse → correlation).
  3. **Reputation-weighted selection** (already present via `select_best`/`select_egress_for_domain`) — keep.
- **Tradeoff:** guard-pinning trades some resistance to a *correlated* network for strong resistance to *Sybil/guard-discovery*; circuit budgets trade IP diversity for latency. Modest bandwidth cost (circuit builds).

### 4.7 TLS fingerprint (JA3/JA4) & HTTP/2 SETTINGS

- **Component:** `stealth_http.rs` (wreq/BoringSSL emulation), `http2_fingerprint.rs`, `tls_profile.rs`.
- **Leak:** The ClientHello cipher suite list, extensions, and ordering form a **JA3/JA4 fingerprint** that identifies the TLS library *and* the impersonation. HTTP/2 SETTINGS + pseudo-header order (the `http2_fingerprint.rs` data) form a second, Akamai-grade fingerprint. Using the **wrong** one (or a stale one) is instantly detectable as automation.
- **Current protection:** **Strong when used right.** wreq BoringSSL reproduces Chrome's JA4; HTTP/2 module is wire-accurate. **Two fatal gaps:** (a) `http2-fingerprint` feature OFF by default → live path is HTTP/1.1 (its own fingerprint), (b) **Tor mode serves a Firefox JS profile over a Chromium TLS** → JA4 says Chrome while JS says Firefox.
- **Defense (fingerprint normalization):**
  1. **Enable `http2-fingerprint` by default** and match the TLS *and* HTTP/2 fingerprint to the SAME browser family as the UA/JS profile. One fingerprint per identity, internally consistent.
  2. **Fix Tor-mode consistency:** when routing through Tor, use a Tor-Browser-consistent fingerprint (Camoufox/Firefox backend, or at minimum a Chromium JS profile instead of the Firefox one — don't mix families).
  3. **Version-fresh profiles:** honor `FINGERPRINT_REFRESH_TTL_SECS` (`:465`, ~90 d) — a stale impersonation is a detection vector.
  4. **Rotate among a curated set** of current browser fingerprints per identity (so all requests don't share one JA4 → a single "persona class").
- **Tradeoff:** fingerprint normalization is nearly **free** (no bandwidth/latency), purely correctness. The only cost is keeping profiles current (CI refresh) and the small risk that a deliberately uniform "all-Tor-Browser" fingerprint creates a smaller anonymity set (which is *desirable* — you want to blend into the Tor Browser population).

### 4.8 OS / application / TCP fingerprint

- **Component:** `network_stealth.rs` `apply_tcp_profile` (TTL, TFO), `StealthProfile` (UA/platform/WebGL/canvas/fonts/TZ/concurrency), `process.rs` flags, `tor_stealth.rs`.
- **Leak:** TCP stack parameters (TTL, window, Fast Open) reveal the OS; JS reveals OS+app; mismatch (e.g., "Windows Chrome" UA + Linux TTL=64 + Linux canvas) is a detect.
- **Current protection:** **Partial.** JS-level stealth is mature. **TCP fingerprint is never applied** (`apply_tcp_profile` zero callers). Tor profile is a Firefox ESR set on a Chromium engine.
- **Defense:**
  1. **Wire `apply_tcp_profile`** into every egress socket (`TcpProfile::Windows` TTL=128 / `::Linux` TTL=64 etc. — `network_stealth.rs:39–66`) so the OS fingerprint matches the impersonated UA.
  2. **Engine↔profile alignment:** make Camoufox/Firefox the default backend when the profile says Firefox (or the default when `is_tor_proxy`), so JS, TLS, HTTP/2, and TCP all agree.
  3. **Letterboxing + normalization** (Tor-Browser-style) so viewport/timezone/concurrency/fonts are uniform across the anonymity set, not per-install.
  4. **Timezone:** stop hardcoding (GROUND-TRUTH flags TZ/DST hardcoded) — derive from the proxy geo + persona as one unit.
- **Tradeoff:** effectively **free** (setsockopt + config correctness). The only cost is ops complexity of the Camoufox backend.

### 4.9 Logging

- **Component:** `browser/trace.rs` `TraceRecorder`; `privacy_pass.rs`; scattered `eprintln!`.
- **Leak:** When trace recording is on, the disk holds a **complete, timestamped map of every URL + size + duration + screenshot** of a session — an exact replay of user behavior. Even ordinary logs can include raw destination URLs.
- **Current protection:** Weak. `privacy_pass` blocks `private`/`secret` *typed* values only; URLs are ordinary strings.
- **Defense (metadata minimization):**
  1. **Redact by default:** strip query strings, truncate paths, never log full URLs unless `--trace` explicitly requested.
  2. **Ephemeral traces:** trace ZIPs default to a temp dir with a short TTL + deletion, not persistent archives.
  3. **Rotate/limit log retention**; route logs through a policy that drops destination identifiers.
- **Tradeoff:** near-zero cost (a logging layer + defaults). Redaction slightly hampers debugging (hence opt-in full traces).

### 4.10 Identifiers

- **Component:** `BrowserSession` `persona_seed` (stable), `fingerprint_id`, `proxy_geo`, `timezone`, `campaign_id` (`session.rs:296–335`); `cookie_farm.rs`; temp dirs `tallow-chrome-{port}`.
- **Leak:** A stable `persona_seed` is a **persistent behavioral identity** — it re-links every session of a user/campaign across time, defeating rotation. `fingerprint_id` similarly pins a device profile. The temp-dir name `tallow-chrome-{port}` identifies the tool on disk.
- **Current protection:** Partial. `campaign_id` provides compartmentation *when set*; the coherence bindings are identity-neutral builders, so they're optional. But the *default* model favors stable identities for realism.
- **Defense (identity rotation / ephemeral identifiers):**
  1. **Rotate the whole coherence unit together** — `persona_seed` + `fingerprint_id` + `proxy_geo` + `timezone` + UA must change as one block on rotation (never one in isolation, which breaks coherence and looks broken).
  2. **Ephemeral by default:** mint a fresh identity per campaign/run; make *stable* the opt-in.
  3. **Non-identifying temp dirs** (`tallow-chrome-{random}` instead of `{port}`).
- **Tradeoff:** identity rotation can break cookie-based login/state (hence cookie_farm regenerates); costs a little realism. **Free otherwise.**

### 4.11 Persistent state

- **Component:** `browser/session.rs` (SQLite, "PQC"-encrypted); shared session DB + `request_queue` global + EventStore/CheckpointStore.
- **Leak:** Persisted cookies/sessionStorage carry **tracking identifiers** that re-identify the same operator across runs (the "anti-amnesic" design is the opposite of what anonymity wants). Shared DBs let one campaign's artifacts correlate another's (no cross-campaign isolation unless campaign keys are consistently passed). The "PQC" encryption is a weak, unauthenticated keystream.
- **Current protection:** Encrypted-at-rest (but weak scheme); `campaign_id` compartmentation exists but is opt-in and inconsistently threaded.
- **Defense (compartmentation + ephemerality):**
  1. **Per-campaign isolated SQLite DBs** — one session/event/checkpoint DB per `campaign_id`, never a shared store.
  2. **Ephemeral by default:** no persistent cookies/localStorage unless a job explicitly opts into a durable session; session TTL.
  3. **Real AEAD** for any persisted state (replace the SHA-256 keystream XOR with ChaCha20-Poly1305 / AES-GCM — the primitives already exist in `crypto.rs`).
- **Tradeoff:** per-campaign DBs cost a bit of disk and setup; ephemerality breaks durable login (opt-in restores). **Low latency impact.**

### 4.12 Telemetry

- **Component:** `agent_observability.rs` (`OtelSpan`, `SpanBuffer`, `EventStore`, `CheckpointStore` with `agent_id`/`trace_id`); `otel_pass.rs` (lint only).
- **Leak:** Telemetry persists a **full trace of activity correlated to `agent_id` and `trace_id`** — request counts, timings, outcomes, working memory — in an append-only SQLite event store. If exported to an OTLP collector (Jaeger/Tempo), it ships your entire behavior profile, including destinations, off-box.
- **Current protection:** Minimal — raw spans, no redaction, no local-only aggregation. `otel_pass.rs` only validates `@observable` annotations (metric_name/slo), does not enforce privacy.
- **Defense (privacy-preserving telemetry):**
  1. **Local-only aggregation by default:** aggregate counters (requests, status codes, latencies) locally; never export raw per-request spans or URLs.
  2. **Hash identifiers** (agent_id → salted hash) before export; strip trace/span correlation across runs.
  3. **No destination in telemetry:** record domain *category* or a redacted hash, not the hostname.
  4. **Opt-out by default / ephemeral retention.**
- **Tradeoff:** almost free (aggregation + hashing). Loses some debugging fidelity; the price of not de-anonymizing yourself.

### 4.13 SNI / plaintext handshake (ECH)

- **Component:** `dpi_bypass.rs` (`EchConfig`, `fetch_ech_via_dns/doh`); `stealth_http.rs`.
- **Leak:** The TLS SNI field is plaintext (unless ECH), so an on-path observer sees the destination even over HTTPS. Pre-ECH, SNI + timing is enough to rebuild the connection graph.
- **Current protection:** **ECH machinery exists but is not wired** onto the live HTTP path (the `stealth_http` wreq client doesn't set ECH).
- **Defense:** wire `EchConfig`/`fetch_ech_config` into `stealth_http` and the browser context so SNI is encrypted (outer SNI = cover host). Combine with remote DNS (§4.5) so neither DNS nor SNI leaks the destination.
- **Tradeoff:** ECH needs server support (Cloudflare etc.); when unsupported, `retry_without_ech` (`dpi_bypass.rs:290`) falls back. Adds one HTTPS-record DNS lookup + negligible latency. **High value, low cost for the destination-leak class.**

---

## 5. Quantified Tradeoff Matrix (privacy × latency × bandwidth)

Each defense, costed in the three axes Tallow actually pays in. Baseline = current HTTP-first scrape (proxy + stealth TLS).

| Defense | Leak fixed | Privacy gain (0–5) | Latency cost | Bandwidth cost | Default? |
|---|---|---|---|---|---|
| Human-Weibull timing morphing | bot-detection | +0 (anti-bot) | 0 (already paced) | 0 | ON (already) |
| **Fixed-size envelope padding** | L2 size | +2 | +0 | **+2–4×** (small requests) | OFF (opt-in sensitive) |
| **Cover traffic / dummy packets** | L1 timing, L2 | +3 (unobservability) | +0 | **+2×** (50% duty) | OFF (opt-in) |
| Exponential (Poisson) per-request jitter | L1 timing (GPA) | +3 | **+s–min** | +0 | OFF (batch only) |
| Garlic bundling (many→one envelope) | L2 count/length | +2 | +0 | **−** (amortizes) | ON for HTTP-fast-path |
| **Per-domain circuit/context isolation** | L4 connection graph | **+4** | **+1–3 s/domain** (circuit build) | + (IP burn) | **ON (recommended)** |
| Remote-DNS / v4-only / DoH-uniform | L5 DNS | +4 | +10–100 ms | 0 | ON (bug-fix) |
| Guard-pinning + circuit budget | L6 relay pattern | +3 | +0 | small | ON |
| **Enable HTTP/2 fingerprint + TLS/JS consistency** | L7 fingerprint | +3 (correctness) | 0 | 0 | **ON (recommended)** |
| Wire TCP fingerprint + Camoufox alignment | L8 OS/app | +2 | 0 | 0 | ON |
| ECH wiring | L13 SNI | +3 | +negligible | 0 | ON where supported |
| Redact logs / ephemeral traces | L9 | +2 | 0 | 0 | ON (default) |
| Identity rotation (coherence unit) | L10 identifiers | +3 | 0 | 0 | per-campaign |
| Per-campaign isolated DBs + ephemeral state | L11 persistent | +3 | 0 | 0 | ON (recommended) |
| Local-only aggregated, hashed telemetry | L12 | +3 | 0 | 0 | ON (default) |

**Reading the matrix:** the highest *privacy-per-latency* wins are the "free" correctness fixes — DNS/dual-stack closure, TLS/HTTP2/TCP fingerprint normalization, ECH, logging/telemetry minimization. The highest *privacy-per-bandwidth* win is **per-domain isolation** (stops the connection-graph leak with latency, not bandwidth). The genuinely *expensive* defenses (cover traffic, exponential jitter, aggressive padding) buy GPA-grade unobservability that a scraping tool rarely needs — keep them opt-in per sensitive job.

---

## 6. What Tallow Does NOT Need to Build (scope discipline)

- **A full mixnet (Loopix/Nym) client** — mixing needs volume Tallow's single-instance scraping won't provide; latency (seconds–minutes) kills the browser use-case. Adopt the *ideas* (padding, cover traffic, jitter as a dial) not the *network*. See agent01 §4.4.
- **Homomorphic/PIR** — only relevant for database lookups against an index that exposes a PIR API; not a general web-anonymity tool. See agent01 §4.9.
- **Per-request Tor circuits** — NEWNYM's 10 s cap makes it infeasible; circuit *budgets* (per-batch) are the right granularity.

---

## 7. TOP 5 METADATA-LEAK FIXES FOR TALLOW (ranked by value/cost)

### Fix 1 — Per-domain egress & circuit isolation (kill the connection-graph leak) [VALUE: HIGH, COST: MEDIUM]
- **Do:** make `execute_request` select and *stably bind* a per-domain egress (own Tor circuit via `TorPool::isolate`, or own browser context via `create_browser_context_with_proxy` `cdp.rs:848`), and **fix the sticky bug** (`antibot.rs:405` — don't `sticky.remove` every call). Add a `RotationPolicy::PerBatch` circuit budget. Never let one circuit/context visit two distinct domains.
- **Files:** `src/browser/antibot.rs`, `src/browser/proxy.rs`, `src/tor/pool.rs`, `src/browser/cdp.rs`.
- **Why #1:** L4 (destination correlation / connection graph) is the leak that defeats *all* IP rotation. Everything else you hide is pointless if an observer can see "the same operator hit A, B, C in sequence."

### Fix 2 — Uniform DNS + dual-stack leak closure [VALUE: HIGH, COST: LOW]
- **Do:** force `Socks5Connector::connect_hostname` (remote DNS) at every site, call `happy_eyeballs_connect_v4` when proxied, and route any local resolution through DoH over the chosen provider. 
- **Files:** `crates/tallow-net/src/privacy/socks5.rs`, `src/browser/network_stealth.rs`, `crates/tallow-net/src/privacy/doh.rs`.
- **Why #2:** a single local-DNS or IPv6-divert path silently de-anonymizes every destination. Cheap correctness bug-fix with maximal impact.

### Fix 3 — Fingerprint normalization: enable HTTP/2, make TLS/TCP/JS consistent [VALUE: HIGH, COST: LOW]
- **Do:** flip `http2-fingerprint` on by default; wire `network_stealth.rs::apply_tcp_profile` into egress sockets (currently zero callers); make the engine match the profile (Camoufox/Firefox backend when the profile is Firefox — fixes the Tor Browser Firefox-JS-on-Chromium-TLS contradiction in `tor_stealth.rs`); keep profiles version-fresh.
- **Files:** `Cargo.toml`, `src/stdlib/stealth_http.rs`, `src/browser/network_stealth.rs`, `src/browser/process.rs`, `src/browser/tor_stealth.rs`.
- **Why #3:** an internally-*inconsistent* fingerprint (Firefox JS + Chromium TLS + Linux TCP) is a WAF's clearest bot signal. Fixing it is nearly free and removes the most detectable gap.

### Fix 4 — Activate the real `TrafficShaper` as opt-in padding + cover traffic [VALUE: HIGH, COST: LOW-MED]
- **Do:** wire `crates/tallow-net/src/privacy/traffic_analysis.rs` (fixed-size `pad_packet` + `dummy_packet`) into the HTTP-first send path as an opt-in per-job "unobservability" layer; pair with garlic-style bundling on the fast path to amortize the padding cost. Default OFF (bandwidth), ON for flagged-sensitive jobs.
- **Files:** `crates/tallow-net/src/privacy/traffic_analysis.rs`, `src/stdlib/stealth_http.rs`.
- **Why #4:** it's the *only* real traffic-analysis primitive and it's dead code. Activates size-hiding + timing-hiding with a small wiring effort; the primary cost (bandwidth) is opt-in.

### Fix 5 — Compartment persistent state & telemetry per campaign [VALUE: HIGH, COST: MEDIUM]
- **Do:** one isolated SQLite session/EventStore/CheckpointStore per `campaign_id` (stop sharing across campaigns); make persistent cookies/state **ephemeral by default**; redact destination URLs in logs/traces and aggregate+hash telemetry locally before any export; replace the unauthenticated keystream session "encryption" with real ChaCha20-Poly1305.
- **Files:** `src/browser/session.rs`, `src/agent_observability.rs`, `src/browser/trace.rs`, `src/stdlib/request_queue.rs`.
- **Why #5:** closes the *local forensic* surface — persistent identities, cross-campaign correlation, and raw behavior traces that can de-anonymize the operator's own campaigns.

---

## 8. Priority Sequencing

1. **Fix 2 + Fix 3 (correctness, ~free)** — ship first. They remove the cheapest-to-exploit leaks (DNS, fingerprint inconsistency) with zero latency/bandwidth cost.
2. **Fix 1 (per-domain isolation)** — the highest metadata-resistance win; do it together with the agent01 "wire real Tor egress" work since both touch `execute_request`/`TorPool`.
3. **Fix 5 (compartmentation)** — land before any multi-campaign production use; it's the operational hygiene gate.
4. **Fix 4 (TrafficShaper)** — optional unobservability for the jobs that need it; benchmark duty-cycle vs. anti-bot volume first.

---

## 9. Source Notes

- **Tallow ground truth (this run):** direct reads of `src/browser/{antibot,traffic_morph,process,http2_fingerprint,tor_stealth,network_stealth,session,trace,cdp}.rs`, `src/stdlib/{stealth_http,http,request_queue}.rs`, `src/{interp,agent_observability,privacy_pass,otel_pass}.rs`, `crates/tallow-net/src/privacy/traffic_analysis.rs`, plus `docs/mega/tallow-1000x-upgrade-2026/GROUND-TRUTH.md` and `docs/research/agent01_anonymity_networks.md`.
- **External primary sources (confirmed this run):**
  - Tor circuit padding & WTF-PAD: `spec.torproject.org/padding-spec/circuit-level-padding.html` ("extension of the WTF-PAD event-driven state machine design"); WTF-PAD paper (arXiv:1512.00524) — fixed-size cell padding + adaptive padding for website-fingerprinting defense.
  - TLS fingerprinting: FoxIO JA4 (`github.com/FoxIO-LLC/ja4`) — ClientHello attribute fingerprinting; Cloudflare JA4 signals blog (inter-request fingerprinting); ECH hides SNI.
  - Tor Browser anti-fingerprinting: Tor Project manual/support (letterboxing, UA spoofing, canvas blocking, first-party isolation, `privacy.resistFingerprinting` uniformity philosophy).
- **Method caveat:** quantitative overhead figures (×2–4 bandwidth, 1–3 s circuit builds) are engineering estimates grounded in the code and Tor/WF literature, **not** measured benchmarks on Tallow — flag any use in capacity planning for measurement (see Flags).

---

## 10. Flags

- **REQUIRES BENCHMARK:** (a) `TrafficShaper` fixed-size padding overhead on Tallow's real request-size distribution; (b) cover-traffic duty-cycle vs. anti-bot volume-trigger thresholds; (c) per-domain Tor-circuit isolation's latency & NEWNYM throughput; (d) garlic-bundling overhead saving on the HTTP-fast path; (e) ECH success rate across Tallow's target sites.
- **UNVERIFIED:** exact Tor circuit-build latency and NEWNYM throughput on this host (depends on network); quantitative bandwidth-inflation factors are estimates, not measurements.
- **CONSISTENCY NOTE:** several claims in the `tallow-security` / `tallow-proxy-architecture` skills are STALE — specifically "fetch() is barebones (no proxy/stealth)" (now false; `fetch` → `unified_get` honors proxy) and "`select_proxy_for_domain` uses the URL only for cookie bookkeeping / no relaunch" (now false; Step 2b `antibot.rs:523` relaunches on the chosen proxy). This report reflects the **current** code. The zero-caller claims for `TrafficShaper` and `apply_tcp_profile` are **still true**.
- **SCOPE:** this report is Tallow-internal metadata defense. It intentionally does **not** re-audit the whole repo, propose a mixnet, or rank products.
