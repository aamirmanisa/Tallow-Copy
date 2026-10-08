# Tallow 1000x Upgrade — Ground-Truth Map

**Generated:** 2026-08-13 · 10 read-only audit agents · ~323K LOC Rust
**Source reports:** `docs/mega/tallow-1000x-upgrade-2026/*.md`

---

## 0. Executive Verdict

Tallow is **far more real than the prior "mostly stubbed" assumption**. The 10-agent
read-only audit found **zero `todo!()`/`unimplemented!()`** in the OSINT stdlib and
confirmed the core compiler, stealth stack, crypto primitives, proxy pool, Tor module,
and compliance passes are **genuinely implemented and wired**. The upgrade is not
"fill in a hollow shell" — it is a **targeted set of ~12 wiring/extension tasks**,
each with a concrete file:line seam.

The "1000x" is achievable through **three orthogonal levers**, in order of impact:

1. **HTTP-first execution** (skip browser launch when a page is static) — biggest single speed win.
2. **Parallelism** (40–80 workers via the existing JobQueue, not per-URL subprocesses).
3. **Camoufox/Firefox stealth backend** (engine-level fingerprint parity Chromium can't match).

---

## 1. Corrections to Prior Assumptions

| Prior belief | Actual (audit-verified) |
|---|---|
| "osint.rs has 2 stubs, deals.rs 10" | **False.** Zero `todo!()`/`unimplemented!()`. Stubs use a `"status":"contract_stub"` JSON idiom. |
| "http.tl is a stub" | `http.get/post/put/delete` **fully implemented** in Rust (`http.rs:406-590`); `.tl` is type-decls only. |
| "Cranelift JIT is wired" | JIT is **real code but dead** — triple-gated (Cargo feature + `#[cfg]` + `TALLOW_JIT=1`) and **zero call sites**. |
| "PQC vault is shipping" | PQC (`pqc.rs`) is **real ML-KEM but never called** — `pqc_enabled` defaults false (`db.rs:151`), zero callers. |
| "ip_pool backends are placeholder" | Only `StubDpdkBackend`/`IoUring` alias are stubs; `EpollBackend` + `ProxyPool` are **real**. |
| "SM2 crypto is real" | **STUB** — Ed25519 stand-in (`crypto.rs:7535`). |

---

## 2. Subsystem Map — REAL / STUB / ORPHANED / GATED

### 2.1 Browser backend (`browser-backend.md`)
- **Chromium hard-coded at every layer** — `BrowserConfig.chrome_path` (`process.rs:24`),
  `find_chrome_path()` (`:544`), Chromium-only launch flags (`process.rs:141`).
- **Injection seam:** `BrowserConfig` → `BrowserProcess::launch` (single choke point,
  12 call-sites funnel through it). Client side: `CdpClient` → `BrowserTransport` trait.
- **Bonus:** Tallow already emits **Firefox HTTP/TLS fingerprints** — only the engine is missing.
- **Action:** add `BrowserBackend` enum (Chromium | Camoufox), `backend` field defaulting
  to Chromium so the 12 `..Default::default()` sites stay source-compatible.

### 2.2 Stealth / anti-detection (`stealth-antidetection.md`)
- **REAL (mature):** navigator/UA/ClientHints, canvas (content-keyed noise), screen,
  TCP fingerprint, behavior sim, antibot orchestrator, coherence validator/auto-fix,
  DPI/ECH/reality.
- **REAL-but-weak (JS/CDP ceiling):** WebGL (missing `WEBGL_debug_renderer_info`),
  AudioContext (no AudioWorklet), fonts (JS-only, rasterization unchanged), WebRTC (JS proxy).
- **Top 5 gaps (ranked):** (1) fonts not rasterization-level, (2) WebGL debug-renderer leak,
  (3) timezone/DST hardcoded, (4) WebRTC JS-proxy only, (5) divergent legacy fingerprint engine.
- **Action:** these 5 are precisely what a Camoufox (C++/binary-level) backend closes.

### 2.3 HTTP layer (`http-first-execution.md`)
- **Two clients, never combined:** ureq v3 (SOCKS5 proxy, **no** TLS fingerprint) +
  wreq v5 (BoringSSL TLS fingerprint, **no** proxy). `reqwest` only in browser-adjacent code.
- **`fetch()` works** (`interp.rs:3341-3431`) but is **barebones**: throwaway agent,
  **no proxy, no stealth**.
- **Proxy detection bug:** `detect_proxy()` (`http.rs:60-76`) applied only to ureq path;
  **silently ignored** by the default `stealth-http` branch and `fetch()`.
- **Action:** unify — make the stealth (wreq) path honor `TALLOW_PROXY`/`TALLOW_TOR`,
  and give `fetch()` the same proxy+stealth treatment. This is **the** HTTP-first seam.

### 2.4 Proxy / Tor / networking (`proxy-tor-networking.md`)
- **REAL:** `ProxyPool` (sticky/health/round-robin/`report_blocked`, SOCKS5+RFC1929 probe
  `proxy.rs:544-701`), `proxy_intelligence` (200+ ASN DB + IPQS/ipinfo), `free_proxies`,
  `ipv6_pool` (IPv6 + mobile via AT/ADB), `circuit_breaker`, `ippool` binding selector.
- **Tor module REAL + wired to CLI** (`main.rs:6286`) and stdlib (`interp.rs:8180-8203`),
  but `TorPool::attach_browser`/`fresh_circuit` (`tor/pool.rs:91-155`) have **zero callers**;
  `--tor` hardcodes `socks5://127.0.0.1:9050` (`main.rs:5716`).
- **Stub:** `distributed/relay.rs` `CdpRelay::start()` — no real QUIC listener (`:28-35`).
- **Critical bug:** `select_proxy_for_domain` (`antibot.rs:525`) selects a proxy but only uses
  the URL for cookie bookkeeping — `page.navigate` (`:555`) runs on a **fixed-proxy browser**.
- **Action:** wire `TorPool` into egress; make `select_proxy` actually (re)launch on the
  chosen proxy; add residential/mobile provider connectors (auth fields exist, no code).

### 2.5 Scraping / crawling / extraction (`scraping-crawling.md`)
- **REAL:** `AdaptiveCrawler` (HTTP-first + browser fallback), `CrawlPipeline`,
  `CrawlQueue` (priority + dedup + sha256 cache), `SchedulerDaemon`, `JobQueue` + SQLite/Redis,
  `StructuredDataExtractor`, `SchemaExtractor`, `SmartExtractor` (4-tier), `HtmlParser`,
  `Extract.*` stdlib, `content_fingerprint_*` (BLAKE3 SimHash via FFI).
- **DORMANT:** `LlmExtractor` (full Crawl4AI-style schema-gen) — real but **not in `mod.rs`**.
- **MOCK-ONLY:** `ml/embeddings`, `ml_matcher`, `vector_store` (`ml/mod.rs:4-6`).
- **STUB (unwired `// native`):** `crawler_from_sitemap/links`, `page_cache_create`,
  `structured_data_extract` (`browser.tl:305-356`) — no Rust FFI symbols.
- **Action (1000x crawl):** (a) register `llm_extract` + default-on schema-first;
  (b) wire delta/no-op (glue); (c) parallelize via existing `JobQueue` (currently max 4
  subprocesses); (d) enforce HTTP fast path; (e) real Parquet/S3 + `batch_write`.

### 2.6 OSINT / data stdlib (`osint-stdlib.md`)
- **REAL:** `osint.rs` (26 fns), `gama_api.rs` (13 fns — full ordering-API with
  login/brute/IDOR enumeration), `azure_app_proxy`, `azure_sql`, `forensics`,
  `substack`, `medium`, `beehiiv`, `wordpress`.
- **MIXED:** `azure_phish` (poll_codes stub; password_spray CSV path not impl),
  `deals.rs` (29 real fns + 5 contract_stubs).
- **ORPHANED (dead, not compiled):** `edgar.rs`, `filings.rs`, `market.rs` —
  fully implemented but **not `pub mod`-declared**. `deals.rs` reachable only via `dealhunter` CLI.
- **Ranked fill order:** (1) wire edgar/filings/market into `mod.rs` (instant unlock),
  (2) wire `deals` into interpreter, (3) `poll_codes`, (4) `password_spray` CSV,
  (5) `check_stock`/`check_in_store`, (6) azure_sql real TDS login, (7) remaining contract_stubs,
  (8) `eco_calendar` + `edgar.search`.

### 2.7 Crypto / vault / security (`crypto-vault-security.md`)
- **REAL:** ChaCha20-Poly1305 (`crypto.rs:341`), XChaCha20 (`:1044`), X25519 (`share.rs:105`),
  ML-KEM-768/1024 (`pqc.rs:145`), Shamir GF(256) Lagrange (`share.rs:372-533`),
  SLH-DSA/FALCON/FrodoKEM/McEliece/BLS/GOST/SM4/SM3. HSM = real PKCS#11 via `cryptoki`.
- **STUB:** SM2 (`crypto.rs:7535`, Ed25519 stand-in).
- **NOT wired:** PQC hybrid vault — `pqc_enabled=false` (`db.rs:151`), zero call sites.
  Second layer = **unauthenticated** BLAKE3-keystream XOR (`pqc.rs:117-138`), not a 2nd AEAD.
- **Hardening gaps:** no `zeroize`; `#[derive(Debug)]` on secret structs; raw private keys
  in plaintext result structs (`crypto.rs:1724`, `pqc.rs:211`); shallow sigstore verify.
- **Action:** wire PQC (default-on or policy-gated), replace XOR layer with real AEAD,
  add `zeroize` + manual non-Debug secret types.

### 2.8 Compliance passes (`compliance-passes.md`)
- **29 passes** (~23.8K LOC). **27 wired** (`main.rs:7543-7641`); **2 dead**
  (`crypto_policy_pass`, `pec_pass` — implemented + tested, `pub mod` in `lib.rs`, zero refs).
- **7 unconditional** (default-on, block build): legal, stealth, privacy, consttime, consent,
  sast, nis2. **20 annotation-gated** (opt-in, un-annotated passes trivially).
  **2 unwired** (dead).
- **Action:** wire the 2 dead passes; add PQC-policy path; flip gated passes to deny-by-default;
  close compile-vs-runtime gap (`@enclave`/`@mpc`/`@zk` don't provision real TEEs/proofs);
  promote critical warnings to errors.

### 2.9 Compiler / interpreter / JIT (`compiler-jit-performance.md`)
- **JIT = dead code:** real Cranelift (`jit.rs:501-593`) but Cargo-feature-gated
  (`Cargo.toml:178-237`), `#[cfg(feature="jit")]` (`lib.rs:10-11`), env-gated (`TALLOW_JIT=1`),
  **zero call sites**; only compiles integer scalars → `Value::Int`.
- **Interpreter = recursive tree-walker** (`interp.rs:1572`): 30-variant `Value` with `Box`
  allocations (`:140-238`), `Vec<HashMap>` scope chain (`:595-637`), ~100-way string match per
  identifier (`:1582-1692`), linear-scan struct fields (`:147`), all-args-cloned calls (`:3144`).
- **18 concrete bottlenecks** indexed in report.
- **Action:** JIT is *not* the near-term 1000x lever — parallelism + HTTP-first are. JIT wiring
  is a later multiplier once the tree-walker is the remaining hot path.

### 2.10 Tests / docs / integration (`tests-docs-integration.md`)
- **`browser_contracts.rs` (facade) would FAIL today** — `browser.goto` **not wired** into
  TL dispatch.
- **P0:** re-register the browser facade, then wire `browser.goto` or drop its dead tests.
- Stale Phase-3 test results (June); known `.passed()` sentinel failure.

---

## 3. Ordered Implementation Plan

### Phase 0 — Correctness (unblock, 1 day)
1. Re-register browser facade + wire `browser.goto` (or prune dead tests) — `tests-docs`.
2. Wire `edgar.rs`/`filings.rs`/`market.rs` into `mod.rs` — instant OSINT unlock (dead → live).
3. Wire `deals.rs` into interpreter dispatch.

### Phase A — Stealth parity (Camoufox backend)
4. Add `BrowserBackend` enum + `backend` field (default Chromium, source-compatible).
5. Implement `BrowserTransport` trait + `BiDiClient` twin for Camoufox.
6. Camoufox launch path (geckodriver/BiDi) + `--proxy-server`-equivalent + geoip/timezone
   alignment to exit country.
7. Close the 5 stealth gaps (fonts rasterization, WebGL debug renderer, TZ/DST, WebRTC, legacy engine).

### Phase B — 1000x speed
8. **HTTP-first execution:** unify ureq (proxy) + wreq (TLS fingerprint) into one stealth client
   that honors `TALLOW_PROXY`/`TALLOW_TOR`; give `fetch()` proxy + stealth.
9. **Parallelism:** 40–80 workers via existing `JobQueue`/Redis (replace max-4 subprocesses).
10. **Delta/no-op crawl:** wire `content_fingerprint` dedup into pipeline (glue, logic exists).
11. Register `llm_extract` + default-on schema-first extraction.

### Phase C — Feature fill & hardening (audit-priority order)
12. Wire PQC vault + replace unauthenticated XOR layer with real AEAD; add `zeroize` + non-Debug secrets.
13. Wire Tor into automatic egress (`TorPool::attach_browser`, `fresh_circuit`); fix
    `select_proxy_for_domain` to actually relaunch on chosen proxy.
14. Wire 2 dead compliance passes + deny-by-default + real TEE/MPC/ZK provisioning.
15. Fill remaining stubs: `poll_codes`, `password_spray` CSV, `check_stock`/`check_in_store`,
    azure_sql TDS login, `CdpRelay` QUIC listener, Parquet/S3 `batch_write`.
16. **Later:** wire Cranelift JIT (after tree-walker is the remaining hot path).

---

## 4. Top Priorities (highest ROI, lowest effort)

| # | Task | Subsystem | Effort | Impact |
|---|---|---|---|---|
| 1 | Wire edgar/filings/market into `mod.rs` | OSINT | 1 file | Instant (dead→live) |
| 2 | Re-register browser facade + `browser.goto` | tests | 1 file | Unblocks browser path |
| 3 | Unify proxy + TLS-fingerprint into one HTTP client | HTTP-first | medium | Biggest speed win |
| 4 | Camoufox backend enum + launch | stealth | large | Engine-level parity |
| 5 | Parallelize via JobQueue (40-80 workers) | crawl | medium | 1000x throughput |
| 6 | Wire PQC vault + zeroize | crypto | medium | Security hardening |
