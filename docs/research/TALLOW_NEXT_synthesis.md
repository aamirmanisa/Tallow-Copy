# TALLOW NEXT — Consolidated Architecture Map, Capability Matrix & Threat Model

**Working synthesis** (Agents 1–9 complete; Agents 10–11 red-team + global-intel in progress)
**Date:** 2026-08-15 · Sources: `docs/research/agent01…09_*.md` + Phase 0 implementation (this session)

> ⚠️ **Corrections applied vs. the agent baseline tables:** Agents 1/2 wrote their
> baseline tables *before* this session's Phase 0 implementation. The following
> items they flagged as "zero-caller"/"STUB"/"hardcoded" are now **fixed and verified**
> (lib+bin compile clean, tests pass):
>   - `--tor` hardcodes `socks5://127.0.0.1:9050` → now detects system Tor, uses `socks5h://` (remote DNS) (`main.rs`)
>   - `BrowserPool.create` launches direct-IP → now honors `TALLOW_PROXY`/`TALLOW_TOR` (`interp.rs`)
>   - `CdpRelay` QUIC listener STUB → **real quinn endpoint**, routes CDP over QUIC streams (`distributed/relay.rs`, 23 tests)
>   - PQC second layer unauthenticated BLAKE3-XOR → **real AES-256-GCM AEAD** keyed by ML-KEM secret; `zeroize` added; `Debug` removed from key structs (`vault/pqc.rs`, 7 tests)
>   - SM2 = Ed25519 stand-in → **real SM2DSA** (GB/T 32918) via RustCrypto `sm2` (`stdlib/crypto.rs`, 124 crypto tests)

---

## 1. What Tallow Is Today

Tallow is a **monolithic Rust binary (~323K LOC)** that is simultaneously:

1. **A privacy-oriented web-scraping/browser-automation client** — drives Chromium over CDP (and Camoufox/Firefox over a Juggler pipe), with a real multi-tier proxy/Tor egress stack and a genuine stealth/anti-detection suite (TLS/HTTP2 impersonation, JS evasion, behavior simulation, fingerprint coherence).
2. **An OSINT/data-access engine** — 90+ stdlib modules including osint, deals, gama_api, forensics, substack/medium/beehiiv/wordpress platform bypasses.
3. **A compiler/runtime** for the `.tl` language (tree-walker interpreter + LLVM/Cranelift backends).
4. **A crypto vault** — real ChaCha20/XChaCha20-Poly1305, AES-256-GCM, ML-KEM-768/1024, SLH-DSA, Shamir, HSM PKCS#11, plus PQC hybrid.
5. **A distributed-browser-pool subsystem** — coordinator, discovery, registry, consistent-hash scheduler (real but currently UNWIRED).

**Architectural model:** single process, recursive tree-walker interpreter, `Value` enum (~30 variants), real async runtime for browser/network ops, a 7-layer IP-hiding cascade (BrowserPool → env → TorPool → ProxyPool → free proxies → IPPool).

---

## 2. Capability Matrix (0–10) — verified

| Domain | Current | Evidence / Source | Top Gap |
|---|---:|---|---|
| IP hiding / proxy rotation | **7** | real ProxyPool+TorPool+free proxies | per-request rotation not wired to nav (now partially fixed) |
| Anonymity / onion routing | **5** | real Tor daemon mgr + NEWNYM + stream isolation | only 1 egress chain; no client-side multi-provider onion |
| Metadata resistance | **1.5** | agent04: IP≈5, size/timing≈0.5, correlation≈1, fp≈2.5, id≈2 | TrafficShaper real but ZERO call sites; TCP fingerprint unwired |
| Network transport | **6** | real QUIC, P2P hole-punch, mDNS, relay fallback | control-plane QUIC relay was STUB (now fixed); relay directory empty |
| Anti-detection / stealth | **7** | real TLS/HTTP2 fp, JS evasion, behavior sim | Tor-mode Firefox-JS-on-Chromium-engine contradiction |
| Cryptography | **7** | real ChaCha/AES/ML-KEM/Shamir/HSM | zeroize sparse; cert/sigstore verify cosmetic; no Noise handshake |
| PQC vault | **5→7** | real ML-KEM hybrid; 2nd layer now AEAD (fixed) | `.twv` on-disk format still single-layer AES (PQC flag not applied) |
| Compiler/interpreter | **5** | real tree-walker + LLVM + dead Cranelift | JIT dead (feature-gated, 0 call sites); recursive stack depth |
| System security / zero-trust | **2** | agent05: monolithic, seccomp never installed | no priv separation, no namespaces/Landlock, no mlock |
| Decentralization | **2** | agent06: real but UNWIRED | no node identity/keys; no auth on messages; Sybil trivial |
| Censorship resistance | **4** | real TLS fp, DPI/ECH bypass + ProtocolMimicry + Geneva evolver all EXIST | machinery exists but almost none wired to live egress (`dpi_bypass.rs` consumer is only anti-bot detection) |
| Supply-chain | **5** | real Ed25519 signing + SLSA v1 + Sigstore keyless + SBOM + BLAKE3 lockfile + Merkle audit | **single-dev trust concentration**; unsigned installers; shallow sigstore verify; L1 self-asserted provenance |
| Compliance | **7** | 27/29 passes wired | 2 dead passes; crypto_policy_pass, pec_pass |

---

## 3. Current Threat Model (formalized)

**Protected assets:** user IP, scrape/search behavior patterns, identity linkage, vault secrets, cookies/sessions, proxy creds, peer topology, stored data.

**Adversaries (per agent04, tiered):**
- **Egress proxy operator** — sees full plaintext + timing + destination + your IP. *The* biggest practical threat for a scraper.
- **Passive on-path observer** (ISP/transit/Tor exit) — sees timing, sizes, durations, SNI, DNS. Drives website-fingerprinting + connection-graph reconstruction.
- **Target website / WAF** (Akamai/DataDome/PX) — sees TLS/JA4, HTTP2 SETTINGS, TCP stack, JS fingerprint, request inter-arrival. Detects automation.
- **Global passive adversary** — sees entry+exit of every hop → defeats low-latency onion via timing correlation (only mixing/cover traffic helps; out of budget for a scraper).
- **Local operator** — sees disk state (logs, traces, session DBs, telemetry) → can de-anonymize own campaigns.

**Nation-state observer (Agent 11 — pending):** the global/large-scale network observer model; endpoint-compromise defeats Tallow regardless of network design.

---

## 4. Highest-Leverage Architectural Directions (from 6 reports)

1. **Wire what's already real** (the single biggest win across all agents):
   - `TrafficShaper` (padding + constant-rate + cover) → real production call site on sensitive ops
   - TCP fingerprint `apply_tcp_profile` → browser launch
   - Enable the HTTP/2 fingerprint module by default
   - Fix `select_proxy_for_domain` sticky-session deletion (`antibot.rs:405`)
   - Resolve the Tor-mode Firefox-JS-on-Chromium contradiction (use Camoufox backend for Tor)

2. **Stream isolation + per-request circuit budget** (agent01): use `TorPool::isolate` (IsolateSOCKSAuth) to give each scrape job its own circuit; budget NEWNYM per request.

3. **Metadata compartmentation** (agent04): per-job session/state/log/trace separation so no connection graph spans campaigns.

4. **Control-plane finish** (agent02): WAN relay directory (not empty), QUIC transport fingerprint, route h3 through proxy.

5. **Zero-trust hardening** (agent05): install the existing seccomp filter at runtime; add Landlock/namespaces; separate vault from scraper; mlock secrets.

6. **Decentralization identity** (agent06): add node keypairs + authenticate discovery/heartbeats/CDP; diversity-aware path selection.

7. **Crypto integration** (agent03): wire PQC into `.twv` save path; real cert_verify_chain + sigstore_verify; Noise handshake layer; apply zeroize crate-wide.

8. **1000x performance — 3 compounding levers** (agent08): the work is *wiring, not greenfield*:
   (a) **HTTP-first + pooled stealth client** (#1 win, 10–1000x per static page) — unify ureq (no TLS fp) + wreq (TLS fp, no pool) into one pooled proxy-aware TLS-fingerprinted client; route every URL through it. *(fetch() already routes via unified_get — partially closed.)*
   (b) **JobQueue 40–80-worker parallelism** — `SchedulerDaemon` already raised to 40 concurrent; gap is routing each URL as an independent claimable job (currently OS subprocesses).
   (c) **Delta/no-op crawl** — `CrawlQueue` sha256/ETag dedup + `HttpCacheMiddleware` + BLAKE3-SimHash all built but **default OFF** (`TALLOW_DELTA_CRAWL=1`, `with_content_cache(false)`); flip default on + wire `content_fingerprint`.
   - Defer dead Cranelift JIT (triple-gated, only returns Int) — a *later* multiplier; measure the interpreter hot spots (`compiler_bench`) now.

9. **Censorship: wire the existing stack** (agent07): `dpi_bypass.rs` (XTLS-Vision TLS-hello fragmentation), ECH fetcher, `ProtocolMimicry`, Geneva evolver are all REAL but unwired to live egress — `autonomous.rs:17` only uses dpi_bypass for anti-bot *detection*. Wire them into egress for censorship-resilient paths; adopt pluggable-transport-style modularity (obfs4/Snowflake) only where a real censorship threat exists (🟡-grade, not default).

10. **Supply-chain trust-chain** (agent09 — most critical): **one developer can silently compromise every user today**.
   (a) Sign the installers: `install.sh`/`install.ps1` must verify a signature + checksum, not TLS-only.
   (b) GPG-sign commits + tags; move the release Ed25519 key off the dev laptop (HSM/CI key).
   (c) Real Sigstore verify: Fulcio chain + signature + Rekor inclusion + OIDC identity binding (currently hash+PEM-marker only).
   (d) Real SLSA provenance (L2+, builder-attested) not self-asserted L1.
   (e) CI must build the *actual* `tallow` binary the installers expect (currently builds Tauri `tallowsync` — mismatched).
   (f) Wire the dead `KeyPinStore` TOFU; pin deps + enforce `--locked`; live RustSec/NVD feed not 8 bundled advisories.

---

## 5. Phase 0 Implementation Log (this session — verified)

| Change | File | Tests | Status |
|---|---|---|---|
| Tor egress: `--tor` → system-Tor detect + `socks5h://` | `main.rs` | lib+bin compile | ✅ |
| `BrowserPool.create` honors TALLOW_PROXY/TOR | `interp.rs` | lib compile | ✅ |
| PQC 2nd layer → real AEAD; zeroize; no-Debug | `vault/pqc.rs` | 7/7 pass | ✅ |
| Browser backend-aware binary discovery | `browser/download.rs` | 18/18 pass | ✅ |
| CdpRelay real QUIC listener | `distributed/relay.rs` | 23/23 pass | ✅ |
| Real SM2 (GB/T 32918) | `stdlib/crypto.rs` | 124/124 pass | ✅ |

**Verify:** `cargo check --lib` = 0 errors · `cargo check --bin tallow` = 0 errors
