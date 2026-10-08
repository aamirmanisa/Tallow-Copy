# Tallow Research — Agent 10: Red-Team / Integration-Critic Report

**Role:** Red-team & integration critic. My job is to **disagree**, stress-test every major claim and
recommendation from the 9 research agents, and call out security theater, trust-shifting, and
scope creep. I do not re-audit the whole repo; I read the 9 reports + interim synthesis + GROUND-TRUTH
and spot-checked the source at every point that materially affects a verdict.

**Date:** 2026-08-15 · **Model:** independent critic, not the "yes-and" of the other agents.

---

## 0. The One Thing Wrong With This Program (the pattern)

Every agent produced high-quality, source-verified analysis. But read together they form a clear
pattern: **each agent proposed building a NEW network/abstraction/standard on top of a subsystem
that has ZERO production callers.** Decentralization (agent06) proposes Ed25519 identity, mutual
TLS, rendezvous hashing, resource proofs — for a `distributed` module that **no production code
constructs** (verified: `PoolDiscovery`/`NodeCoordinator`/`WorkDistributor`/`CdpRelay`/`SessionRegistry`
have zero external callers; `src/browser/mod.rs:29` `pub mod distributed;` is the only reference).
Agent01 proposes a custom onion overlay, a mixing stage, and garlic bundling — none of which a
single-operator scraper needs or can make anonymous. Agent02 proposes MASQUE + QUIC-fingerprint
impersonation for a control plane that doesn't run. Agent03/09 propose SLSA L3, TUF, PQC-at-rest
— ladder-climbing and hybrid-crypto for a personal tool.

The single most important integration-critic verdict: **most of the value in these reports is
"wire what is already real and close the cheap, free correctness holes."** Most of the *effort*
they propose is new-network theater that moves trust to code you must now audit yourself, on top
of subsystems that are dormant. This report separates the two.

### What Phase 0 actually fixed (verified, correct)
I confirmed every item in the synthesis's "fixed this session" list:
- **Tor** → `socks5h://` + `detect_system_tor()` (main.rs:5723, 5737). ✅ real.
- **BrowserPool honors TALLOW_PROXY/TALLOW_TOR** via env set at scheduler.rs:846-849 / main.rs:6019-6022, read by `detect_proxy_url()` (http.rs:60-72). ✅ real.
- **CdpRelay real QUIC listener** (relay.rs:48). ✅ real — **BUT still `with_no_client_auth()` (relay.rs:206)**. The synthesis calls this a fix; it is a fix of the *listener*, not of the *auth*. Any future wiring opens an unauthenticated CDP-injection port. See §3.
- **PQC 2nd layer → real AES-256-GCM AEAD** keyed by ML-KEM secret (pqc.rs:111-181). ✅ real — but this is the *primitive*. **The vault is still NOT wired into persistence** (`db.rs:66` flag, `save/open` never call PQC). agent03's U1 remains true.
- **SM2 → real SM2DSA** via RustCrypto `sm2 = "0.13"` (crypto.rs:7543). ✅ real (a stale `// SM2 via Ed25519` comment at crypto.rs:203 is misleading but the code is real).
- **`fetch()` → `unified_get`** (interp.rs:3390). ✅ real.

### What is STILL broken (agents are right, not fixed)
- **session.rs session-data encryption is still an unauthenticated SHA-256-keystream CTR-XOR** (session.rs:418-527). The Phase 0 AEAD fix was applied to the *vault* primitive only, not to persisted session/cookie/persona data. agent04's L11 is live.
- **`select_proxy_for_domain` still `sticky.remove(domain)` every call** (antibot.rs:405) — the per-domain stickiness bug that defeats cross-domain-correlation defense is unfixed even though Step 2b relaunch is real.
- **`TrafficShaper` still has zero production callers** (only its own module + tests). **`apply_tcp_profile` still zero callers.** **`http2-fingerprint` still OFF by default** (Cargo.toml:190/213).
- **distributed subsystem still unwired**; **`cert_verify_chain`/`sigstore_verify` still cosmetic** per agent03; **zeroize still sparse**.

---

## 1. The Five Questions I Was Tasked To Kill

### Q1. Does wiring `TrafficShaper`/cover-traffic actually help a scraper, or just add latency for no real gain against a GPA?

**Verdict: mostly theater for the scraper threat model. REJECT as a priority.**

The traffic-analysis logic is sound in theory but the *application* is wrong:

1. **Cover traffic does not unlink you from a GPA.** Dummy packets injected into one proxy/Tor
   connection all still originate from the same source and exit the same egress. A GPA already
   knows "this is one operator." Dummy traffic only dilutes *which* of your requests are real —
   it does not break the operator↔destination link, which is what a GPA correlates. Unobservability
   requires a **mixing network with volume** (Nym/Loopix), which both agent01 and agent04 concede is
   out of budget for a scraper.

2. **Application-layer dummy packets are trivially recognizable.** `TrafficShaper::dummy_packet()`
   emits a fixed-size all-identical blob. On a real HTTP channel, N byte-identical requests going
   to a destination that returns identical bytes is a screaming anomaly to any WAF (Akamai/DataDome),
   which is exactly the adversary a scraper cares about. Realistic cover requires decoys with
   realistic sizes *and* realistic responses — that is a large, custom, easily-misconfigured system.

3. **The #1 scraper adversary is the egress proxy itself**, which sees full plaintext + timing +
   destination + your IP. Cover traffic does **nothing** against the proxy. The only defense against
   the proxy is end-to-end encryption you control to the target — and HTTPS already provides that to
   the target (which sees it anyway). Padding cannot help where the adversary reads the payload.

4. **The cost is real:** ~2× bandwidth (real money on billed residential proxies) and higher
   request volume that trips anti-bot rate limits. The benefit is a narrow WF-defense against a
   passive on-path observer that a scraper rarely faces.

**Simpler alternative:** For the "hide timing/size" goal, the free correctness fixes (Q2) deliver
the measurable wins. If a *specific* sensitive job truly needs unobservability, use a real Tor
circuit with its fixed 512-byte cells + Tor Browser fingerprint (already in-tree), not a
hand-rolled pad. Keep `TrafficShaper` as dormant code; do not wire it by default or as a headline
feature.

### Q2. Is the "metadata resistance" push realistic, or theater, given Tallow is an IP-hiding scraper?

**Verdict: split — the cheap-correctness core is REAL and worth it; the GPA-grade wings are theater.**

Realistic and high-value (these are the genuine wins of the whole program):
- **DNS leak closure** (force `connect_hostname`/socks5h everywhere, v4-only when proxied, DoH
  through egress). A single local-resolve path silently de-anonymizes every destination. Cheap,
  correct, and directly defeats the most deterministic observer leak.
- **Fingerprint normalization** (enable `http2-fingerprint`, wire `apply_tcp_profile`, make
  TLS/TCP/JS coherent, fix the Tor Firefox-JS-on-Chromium-TLS contradiction). Free, and removes a
  WAF's clearest automation signal.
- **Per-domain egress isolation** (fix `sticky.remove`, give each destination its own circuit/context).
  Stops the connection-graph leak that defeats all IP rotation. This is the single highest-value
  *privacy* fix, not because of "metadata resistance" theory but because it kills cross-campaign
  correlation.
- **Compartmentation** (per-campaign DBs, ephemeral state, redaction, real AEAD for session data).
  Closes the local-forensic surface that de-anonymizes your own campaigns.

Theater (for a scraper): cover traffic, exponential mixing jitter, garlic bundling, "light Sphinx"
onion layering, a "single mixing stage," a Tallow-run relay overlay. These target a GPA — which is
not the scraper's adversary, needs volume to work at all, adds seconds-to-minutes latency, and
(garlic/Sphinx) is custom crypto you'd have to security-review yourself. agent01/04 already flag
them `[REQUIRES BENCHMARK]`/P3 — the honest reading is "do not build."

**The meta-truth:** the loudest leak for an IP-hiding scraper is the egress proxy seeing everything.
No metadata machinery inside Tallow fixes that; only *choosing not to send sensitive things through
a proxy you don't control* does. The metadata-resistance framing quietly assumes an adversary
(passive GPA) that is strictly weaker for Tallow than the adversary it actually has (the proxy + WAF).

### Q3. Does adding MASQUE / QUIC-fingerprint actually reduce risk?

**Verdict: AMEND — real only for the distributed control plane, which is unwired; irrelevant to
scrape egress. Do not build ahead of wiring.**

- **MASQUE** (CONNECT-UDP/TCP over HTTP/3): genuinely valuable *if* you operate your own QUIC
  relay and want it to blend into 443. That is the `CdpRelay`/distributed-pool control plane — which
  has **zero production callers**. For ordinary scrape egress you are already sending TLS over TCP/443
  and it already looks like HTTPS; MASQUE adds nothing there. Building MASQUE before wiring the pool
  is premature. **Simpler:** wire the pool (or don't) first; MASQUE is a layer that only pays on top
  of a running relay network.
- **QUIC/HTTP3 transport-fingerprint impersonation:** only matters if Tallow actually *sends* QUIC
  to targets. Today scrape egress is HTTP/1.1 TCP (ureq/wreq); the only QUIC is the P2P/relay
  data-plane. The **simplest, most privacy-preserving answer is: don't route scrape egress over
  QUIC at all.** QUIC is *more* fingerprintable (distinctive Initial, recognizable UDP layout) and
  *more* throttled/blocked (GFW, enterprise) than TCP/443. Impersonating a browser QUIC stack is
  medium effort with a moving target (must track real Chrome). The value is confined to the relay
  control plane — again, unwired.

Net: both are "solutions looking for a wired problem." Do not spend effort here until the
distributed pool is actually running.

### Q4. Is the zero-trust / sandbox push feasible for a compiler that must spawn browsers?

**Verdict: ACCEPT the cheap subset; REJECT the structural privilege-separation as a priority. It
fights the product's core mission and the threat model doesn't justify it.**

Agent05 mixes two very different classes:

**Feasible and high-value (ACCEPT):**
- `0o600` the vault `.twv`, `0o700` the browser temp profile + scrub on kill (F-05/F-09).
- Redacting `Debug` on secret structs (F-06); `zeroize` + partial `mlock` (F-07).
- **Restore Chromium's own sandbox**: remove `--no-sandbox`, `--disable-gpu-sandbox`,
  `--disable-features=IsolateOrigins,site-per-process`, `--renderer-process-limit=5` from
  default/stealth launch (F-02). Note this is **also an anti-detection win**: real Chrome ships
  with site-per-process on; disabling it is *itself* a bot signal. Remove the flags and you're both
  more secure and more stealthy.
- Authenticate the CDP control plane (`--remote-debugging-pipe` preferred, else random per-launch
  bearer token + explicit loopback) (F-01). A local process owning the browser reads every cookie —
  real, cheap, worth it.
- SSRF/loopback-metadata blocklist by default in `.tl` http/fs (F-08). Cheap, prevents accidental
  exfil.

**Feasibility-flagged / REJECT as priority:**
- **seccomp deny-by-default on `.tl` units** (F-03): `.tl` is a general-purpose language with ~33 fs
  ops + http + net + browser spawn. A deny-by-default BPF requires enumerating every syscall each
  script needs — enormous false-breakage risk, and `.tl` units are *in-process as the user*, so a
  fork+exec shim changes the execution model. The existing `@sandbox` annotation is compile-time
  linting, not an enforcement boundary.
- **Namespaces/Landlock/bubblewrap wrapping the browser** (F-04): wrapping Chromium changes the
  visible process/environment profile, which **directly damages the anti-detection mission** (more
  processes, altered /proc, namespace artifacts). A scraper's whole value is fingerprint coherence;
  sandboxing it to satisfy an enterprise "never trust a process" doctrine is self-sabotage. Firefox
  has no SUID sandbox at all, so you'd be wrapping an unsandboxable browser.
- **mlock of the whole vault region**: bounded by RLIMIT_MEMLOCK; use sparingly, fail gracefully.

**The honest framing:** NIST SP 800-207 zero-trust is corporate-infra doctrine ("never trust any
process") applied to a **single-user, locally-run personal scraper** whose operator runs their own
scripts on their own machine. The realistic threats (malicious third-party `.tl` pulled from
somewhere, a compromised local process sharing the account) are real but low-probability for the
actual user base. Ship the cheap hygiene; do not build a sandboxed browser microkernel on the chance
that a renderer RCE on a scraped page meets a malicious local process. Revisit only if Tallow
becomes a shared/multi-tenant service.

### Q5. Does PQC wiring give real benefit, or is it hybrid-overkill for a scraper vault?

**Verdict: AMEND — the at-rest ML-KEM push is hybrid-overkill; the real value is the cheap
hygiene, and PQC matters only for the (unwired) transport layer.**

- The vault at rest uses **AES-256-GCM / ChaCha20-Poly1305** — symmetric ciphers. Quantum
  (Grover) only halves a symmetric key: AES-256 → 128 effective, still cryptographically safe. So
  **ML-KEM adds no practical at-rest protection**. The `.twv` file is single-layer AES-256-GCM today
  (agent03 U1: `pqc_enabled=false`, `save/open` never call PQC) — and that is **fine**.
- ML-KEM's real value is **key encapsulation for a transport** (PQ Sphinx/onion, PQ Noise), not
  at-rest symmetric storage. There is no such transport wired (the overlay is dormant). So the
  "wire PQC into persistence" recommendation is effort spent on a defense that buys nothing.
- **What actually matters in crypto (ACCEPT, in order):**
  1. **`zeroize` + stop `Debug`/Serialize/plaintext-result on secrets** (agent03 #2). Cheapest,
     highest-impact hardening in the whole program; secrets currently persist in memory and are
     returned as hex strings to the script layer.
  2. **Fix the cosmetic verifiers** — `cert_verify_chain` and `sigstore_verify` return `valid:true`
     for anything with a PEM marker. A verifier that always says "valid" is *worse than no verifier*
     because it manufactures false assurance. At minimum return "unverified" until real (webpki /
     Fulcio chain / Rekor inclusion).
  3. **Replace the unauthenticated SHA-256-keystream XOR session encryption** (session.rs) with
     ChaCha20-Poly1305/AES-GCM — the primitives exist. Malleable, unauthenticated ciphertext for
     cookies/persona/campaign data is a real hole, and it's cheap.
  4. **HKDF instead of ad-hoc BLAKE3 stretching + AAD binding + replay protection** (agent03 #5).
  5. **Noise handshake** (agent03 #4): only once there's a Tallow-to-Tallow transport to protect.
     None exists. Don't build ahead of the need.

Keep the real ML-KEM primitives and the now-AEAD PQC 2nd layer as future-proof transport
components; **do not** spend effort wiring ML-KEM into the at-rest vault.

---

## 2. Verdict Table — Top Recommendations Across All 9 Agents

| # | Recommendation (source) | Verdict | Failure mode / attack surface | Theater or real? | Moves trust elsewhere? | Simpler alternative |
|---|---|---|---|---|---|---|
| 1 | Wire real Tor egress + stream isolation + per-job circuit budget (01/04) | **ACCEPT** | Circuits shared across jobs today = cross-destination correlation; NEWNYM 10s rate-limits per-request rotation | **Real** | No — Tor is the honest egress | Already the highest-ROI; just finish `TorPool::isolate` wiring + `RotationPolicy::PerBatch` |
| 2 | Per-domain egress isolation + fix `sticky.remove` (04 Fix1) | **ACCEPT** | Cross-domain connection-graph leak defeats all IP rotation; `antibot.rs:405` still deletes stickiness | **Real** | No | Fix `sticky.remove` (1 line) + give each domain its own context/circuit |
| 3 | DNS leak closure + dual-stack v4-only (04 Fix2, 07 #1) | **ACCEPT** | Local-resolve path de-anonymizes every destination to ISP/censor | **Real** | No (DoH via egress) | Force `connect_hostname`, v4-only when proxied, DoH through same transport |
| 4 | Fingerprint normalization: http2 on, TCP wired, Tor coherence (04 Fix3) | **ACCEPT** | Firefox-JS-on-Chromium-TLS + HTTP/1.1 default = WAF's clearest bot signal | **Real** | No | Enable `http2-fingerprint`, call `apply_tcp_profile`, match engine to profile (Camoufox for Tor) |
| 5 | Wire `TrafficShaper`/cover traffic (01 §4.3, 04 Fix4) | **REJECT (priority)** | Dummies are recognizable fixed blobs; ~2× bandwidth; trips anti-bot volume; does nothing vs proxy or GPA | **Theater** for a scraper | No | Use real Tor cells + Tor-Browser fp for sensitive jobs; leave TrafficShaper dormant |
| 6 | Custom onion overlay / light-Sphinx / Tallow-run relay network (01 §4.5/4.6) | **REJECT (priority)** | Custom crypto = audit burden; you ARE the network → tiny anonymity set = worthless; latent CDP-injection port if relay wired unauthenticated | **Theater** | **Yes** — replaces trusted Tor with self-audited custom protocol | Run real Tor relays if team-operated; be a Tor *client*, not a network builder |
| 7 | Mixing stage / garlic bundling / exponential jitter (01 §4.4/4.7) | **REJECT (priority)** | Needs volume Tallow lacks; adds seconds-min latency; mixing with 1 operator = no anonymity set | **Theater** | No | Nothing; skip |
| 8 | `TunnelProvider` trait + i2pd backend (01 §4.2) | **AMEND (defer)** | New daemon = new attack surface; i2pd lower throughput; single-provider concern is minor for a scraper | Real but low ROI | Adds provider | Trait extraction is fine; don't wire i2pd — Tor + residential proxies cover the use case |
| 9 | Real CdpRelay QUIC listener + WAN relay directory (02 #1) | **AMEND (defer)** | Control plane unwired; listener now real but `with_no_client_auth()`; empty directory + hardcoded `relay.tallow-lang.org:6880` = trust anchor | Real but premature | **Yes** (relay directory is a trust anchor) | Only proceed if/when the pool is wired and multi-node need is proven; auth before listener exposure |
| 10 | MASQUE as relay/proxy outer transport (02 #2) | **AMEND (defer)** | Only pays on the unwired control plane; irrelevant to scrape egress (already 443 HTTPS) | Real but premature | No | Skip until pool runs |
| 11 | QUIC transport-fingerprint impersonation (02 #4) | **REJECT (egress)** | Only matters if sending QUIC to targets; simpler to not use QUIC for scrape egress | Theater for egress | No | Keep egress on TCP/443; impersonate TLS only |
| 12 | QUIC connection migration / session resume (02 #3) | **AMEND (low)** | Mobile-server scraping only; no value for a server-side scraper | Real but marginal | No | Only if mobile targets; very low priority |
| 13 | `zeroize` + stop exposing secrets in plaintext (03 #2) | **ACCEPT** | Secrets in String/result structs, `Debug`/Serialize dumps them | **Real** | No | Derive `Zeroize`, manual redacting `Debug`, `SealedSecret` boundary |
| 14 | Real `cert_verify_chain` + `sigstore_verify` (03 #3, 09 #2) | **ACCEPT** | Cosmetic verifier returns `valid:true` for forged certs = false assurance | **Real** | No | At minimum return "unverified"; use webpki + Fulcio chain + Rekor inclusion |
| 15 | Wire PQC into `.twv` persistence (03 #1) | **AMEND (low)** | AES-256-GCM at rest is already quantum-safe (Grover halves symmetric keys); ML-KEM adds nothing at-rest | **Overkill** | No | Keep `pqc_enabled=false`; keep ML-KEM for future transport only; drop the misleading flag or wire honestly |
| 16 | Noise handshake (03 #4) | **AMEND (defer)** | No Tallow-to-Tallow transport exists to protect | Real but premature | No | Build when the pool/control channel is wired |
| 17 | Compartmentation: per-campaign DBs, ephemeral state, redaction, real AEAD session (04 Fix5) | **ACCEPT** | Shared DBs + stable `persona_seed` + XOR session ciphertext re-link and de-anonymize own campaigns | **Real** | No | Per-campaign SQLite; ephemeral cookies default; redact URLs; replace session XOR with ChaCha-Poly |
| 18 | System cheap hygiene: 0o600 vault, 0o700 profile+scrub, redacting Debug, CDP token/pipe, SSRF blocklist (05 F-01/05/06/08/09) | **ACCEPT** | World-readable vault + unauthenticated CDP + residual temp cookies = disclosure | **Real** | No | All cheap; do them |
| 19 | Restore Chromium sandbox (remove `--no-sandbox` & site-per-process-disable flags) (05 F-02) | **ACCEPT** | Disabled sandbox = renderer RCE = full user compromise; disabled site-isolation is ALSO a bot signal | **Real** | No | Remove the flags; keep default headless sandbox |
| 20 | seccomp deny-by-default on `.tl` + namespaces/Landlock/bubblewrap browser (05 F-03/04) | **REJECT (priority)** | Deny-by-default breaks ~33 fs ops + browser; wrapping browser damages fingerprint coherence; mismatch with personal-tool threat model | **Theater** for this product | No | Ship the cheap hygiene only; revisit if multi-tenant |
| 21 | Decentralized identity: Ed25519 node keys, mutual TLS, rendezvous hashing, resource proofs (06 P1–P5) | **AMEND (defer entire)** | Whole subsystem has ZERO callers; hardening dead code is wasted; even if wired, a 1-operator pool = no anonymity benefit | Real but premature | Adds trust anchors | Gate ALL of it behind "wire the pool first"; the pool's value is unproven for a solo operator |
| 22 | Encrypted DNS through the egress data-plane (07 #1) | **ACCEPT** | Plaintext DNS reveals every destination to censor/ISP — the single most deterministic leak | **Real** | No | hickory DoH/DoT/ODoH over the same transport |
| 23 | `CensorshipTransport` trait / single egress router (07 #2) | **AMEND** | New abstraction layer; immediate value is already delivered by unified `stealth_http` + proxy | Real but incremental | No | Route `fetch()` + `http.*` through the existing unified client (mostly done); trait optional |
| 24 | Tor obfs4 bridges (07 #3) | **AMEND (defer)** | Only if users are in censored regions; Tor exits are slow/blocked for scrapers anyway | Real but niche | No | Ship obfs4proxy subprocess only if a censor-region requirement exists |
| 25 | ECH wiring + per-network disable (07 #5) | **AMEND** | Hides SNI but censors block ECH (2024+); the plaintext-retry path is itself a signal | Real but limited | No | Wire where supported; disable-on-block; moderate value |
| 26 | HTTP-first pooled client (proxy + TLS-fp + keep-alive) (08 L1, GT #3) | **ACCEPT** | The #1 compounding speed/stealth win; half-open (fetch fixed, wreq lacks pooling/proxy) | **Real** | No | One pooled proxy-aware stealth client behind fetch + http + pipeline |
| 27 | JobQueue 40–80 in-process workers (08 L2) | **ACCEPT** | Real in-tree; replaces per-URL subprocess spawn | **Real** | No | Wire SQLite/Redis backend + in-process workers; default durable backend |
| 28 | Delta/no-op crawl default-on (08 L3) | **ACCEPT** | Protects proxy/bandwidth budget; logic exists (opt-in/env-gated now) | **Real** | No | Enable `with_content_cache(true)` default; wire `content_fingerprint` SimHash |
| 29 | LLM extractor default-on (08 L4) | **AMEND** | **Sends scraped content to a third-party LLM = a NEW data-exfil + trust + egress surface**, and defeats the "don't be detected" mission | Real value, new risk | **Yes** (content leaves Tallow) | Gate behind explicit opt-in; prefer self-hosted/offline model; keep rule/schema extraction first |
| 30 | JIT wiring (08 L5) | **REJECT (now)** | Network-bound workload; Int-only; deopt risk | N/A | No | Measure `compiler_bench` now; wire after network path saturated |
| 31 | Secure install/update path: checksum+signature verify + TUF-lite (09 #1) | **ACCEPT** | **Installers verify NOTHING** — the single place every user is silently compromised | **Real (critical)** | No | Verify checksum + Ed25519/Sigstore sig in `install.sh`/`install.ps1` (fail closed); TUF-lite self-update |
| 32 | CI keyless Sigstore signing + fix `sigstore_verify` (09 #2) | **ACCEPT** | Single on-laptop signing key = one compromised laptop signs for everyone | **Real (critical)** | No (key→workflow identity) | `slsa-github-generator`/cosign OIDC signing in release CI |
| 33 | Reproducible builds (double-build, match SHA) (09 #3) | **AMEND** | Catches a compromised build; but `codegen-units=1`/`lto=fat` slows builds; solo project | Real but incremental | No | Pin toolchain + `--locked` first; bit-for-bit reproducibility is a later ladder |
| 34 | CI trust: pin action SHAs, branch/tag protection (09 #4) | **ACCEPT** | Mutable `@v4` actions + `contents: write` + one owner = supply-chain injection | **Real** | No | Pin actions to SHAs; protect `v*` tags; scoped perms |
| 35 | SLSA L3 provenance + signed SBOMs (09 #5) | **AMEND** | L1 honest label is fine; L3 ladder is process theater until multi-maintainer/multi-user | Theater until scale | No | Sign SBOMs cheaply; chase L3 only when there are independent consumers |

---

## 3. What To Actually Build vs What To Skip (prioritized)

### P0 — Build now (cheap, free, real, high value)
1. **Close the cheap correctness/metadata holes:** fix `sticky.remove` (antibot.rs:405); force
   `connect_hostname` + v4-only when proxied (DNS leak closure); enable `http2-fingerprint` default;
   wire `apply_tcp_profile`; resolve the Tor Firefox-JS-on-Chromium-TLS contradiction.
2. **Crypto hygiene:** `zeroize` + redacting `Debug` + stop returning secrets as plaintext
   structs/hex strings; replace the unauthenticated SHA-256-keystream XOR **session** encryption with
   ChaCha20-Poly1305/AES-GCM; make `cert_verify_chain`/`sigstore_verify` return "unverified" instead
   of `valid:true`; HKDF + AAD + replay.
3. **System cheap hygiene:** `0o600` vault, `0o700`+scrub browser temp profile, CDP bearer
   token/pipe, restore Chromium sandbox (remove the 4 disabling flags), SSRF loopback-metadata
   blocklist default.
4. **Supply chain (critical):** checksum + Ed25519/Sigstore signature verification in
   `install.sh`/`install.ps1` (fail closed); move release signing to CI keyless; pin action SHAs;
   publish the public key out-of-band.
5. **Finish the unification seams:** pooled proxy-aware stealth HTTP client behind `fetch()` +
   `http.*` + `CrawlPipeline` (the #1 speed win); JobQueue 40–80 in-process workers; delta/no-op
   crawl default-on.

### P1 — Build once the above lands
6. **Wire real Tor egress isolation + per-job circuit budget** (`TorPool::isolate` +
   `RotationPolicy::PerBatch`) into `execute_request` — the highest-value anonymity fix.
7. **Per-domain egress isolation** (own circuit/context per destination).
8. **Compartmentation:** per-campaign DBs, ephemeral cookies, URL redaction, local-only aggregated
   telemetry.
9. **Encrypted DNS through the egress** (DoH/DoT/ODoH via hickory over the same transport).

### Skip (do NOT build as priorities)
- **Cover traffic / mixing / exponential jitter / garlic bundling** (Q1 — theater, bandwidth cost,
  WAF anomaly).
- **Custom onion overlay / light-Sphinx / Tallow-run relay network** (Q1/Q2 — self-audit burden,
  tiny anonymity set, trust-shifting).
- **PQC wired into the at-rest vault** (Q5 — AES-256 at rest is already quantum-safe).
- **MASQUE + QUIC-fingerprint impersonation** (Q3 — only for the unwired control plane; keep egress
  on TCP/443).
- **seccomp deny-by-default on `.tl` + namespaces/Landlock/bubblewrap browser** (Q4 — breaks the
  product, fights the fingerprint mission, mismatched threat model).
- **Decentralized identity/mutual-TLS/rendezvous-hashing for the distributed pool** — the entire
  subsystem has zero callers; harden it only if/when it is wired and multi-node need is proven.
- **LLM extractor default-on** — sends scraped content to a third party; new data-exfil surface.
  Opt-in + offline/self-hosted only.
- **SLSA L3 ladder / bit-for-bit reproducible builds** — until there are independent consumers.
- **i2pd backend, connection migration, protocol-agility negotiation, full TUF** — premature or
  marginal for the actual use case.

### The one architectural caveat to carry forward
If *anything* wires `CdpRelay`/the distributed pool, the **`with_no_client_auth()`** (relay.rs:206)
must be fixed to mutual-TLS first, or it is an open CDP-injection port that can read every cookie
and drive every browser. Do not expose that listener before auth. The current "fix" made the
listener real; it did not make it safe.

---

## 4. Flags

- **Scope inflation is the program's systemic risk:** 7 of 9 agents propose building a new
  abstraction/network/standard, most on top of an unwired subsystem. Guard the roadmap against it.
- **Synthesis overstates the PQC fix:** it made the *primitive* a real AEAD, but the vault is still
  not wired to persistence, and **session.rs is still an unauthenticated XOR keystream**. Both are
  open holes, distinct from the vault primitive.
- **CdpRelay "fixed" but unauthenticated:** the listener is real; `with_no_client_auth()` remains.
- **The biggest honest leaks are unfixed and cheap:** session XOR ciphertext, `sticky.remove` bug,
  install scripts verifying nothing, cosmetic cert/sigstore verifiers, secrets in `Debug`/plaintext.
  These should outrank every "new network" proposal.
- **`select_proxy_for_domain` relaunch is real but the stickiness it needs is deleted** — the
  per-domain-isolation claim is half-built.
- **Stale comment:** `crypto.rs:203` still says "SM2 via Ed25519"; the code (crypto.rs:7543) is real
  SM2DSA. Misleading for auditors; fix the comment.
- **`http2-fingerprint` feature remains OFF by default** (Cargo.toml:190/213) — the live HTTP path
  is HTTP/1.1. Flipping it on must be coordinated with the unified-client work so the fingerprint
  stays coherent.
- **Trust anchors to watch:** hardcoded `relay.tallow-lang.org:6880`; the single on-laptop signing
  key; `with_no_client_auth()` relay. Each is a "one compromise = total" point until addressed.

---

## 5. Method / Verification Note

I did not re-audit the whole 323K LOC. I read all 9 agent reports, the interim synthesis,
GROUND-TRUTH, and spot-checked the source at every point that changed a verdict:
`traffic_analysis.rs`, `pqc.rs`, `db.rs`, `session.rs`, `antibot.rs`, `relay.rs`, `main.rs`,
`interp.rs`, `Cargo.toml`, `scheduler.rs`, `pool.rs`, `crypto.rs`. Confirmed: the six Phase-0 fixes
are real; the distributed module is still unwired; `TrafficShaper`/`apply_tcp_profile` still have
zero callers; `http2-fingerprint` still off; session XOR still unfixed; `sticky.remove` still
present; PQC vault still not wired to persistence. External sources (Tor/I2P/mixnet/MASQUE/ECH/TUF/
SLSA/NIST SP 800-207) were weighed for the feasibility and threat-model verdicts above.
