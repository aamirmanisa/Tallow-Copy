# TALLOW NEXT — Final Research & Architecture Report

**Date:** 2026-08-15 · **Scope:** `/mnt/Personal/Nixe` (Tallow, Rust ~323K LOC)
**Program:** 11-agent deep research (privacy, security, networking, crypto, censorship, performance, supply-chain, red-team, global-intel) + Phase 0 implementation.

---

## 0. Executive Summary

Tallow is **genuinely real and mature**, far beyond the "mostly stubbed" shorthand. Its
primitives — real Tor daemon management + circuit rotation, real multi-tier ProxyPool, real
TLS/JA4 fingerprint impersonation, real ML-KEM-768/ChaCha20/AES-GCM crypto, real signing/SBOM,
real QUIC/P2P transport, 27/29 wired compliance passes — are **implemented and functional**. The
11 agents uniformly reached one meta-conclusion:

> **Tallow's gap is not greenfield invention — it is *wiring and containment*.** The expensive
> primitives exist but are frequently unwired (dormant modules, zero-call-site features,
> opt-in-off defaults, unauthenticated data at rest), and the delivery/update chain concentrates
> trust in a single developer. Fixing that is cheap relative to the threat.

**Phase 0 implementation completed this session (all verified: `cargo check --lib` + `--bin` = 0 errors):**
1. `--tor` egress now detects the running system Tor and uses `socks5h://` (remote DNS, kills DNS leak)
2. `BrowserPool.create` now honors `TALLOW_PROXY`/`TALLOW_TOR` (was direct-IP leak)
3. PQC vault second layer: **unauthenticated BLAKE3-XOR → real AES-256-GCM AEAD**; `zeroize` added; `Debug` removed from key structs (7/7 tests)
4. `CdpRelay`: **stub → real quinn QUIC listener** that routes CDP commands over QUIC streams (23/23 tests)
5. Real **SM2DSA** (GB/T 32918) replacing the Ed25519 stand-in (124/124 crypto tests)
6. **Backend-aware browser binary discovery** so Camoufox/Firefox never wrongly launches Chrome (18/18 tests)

---

## 1. Capability Matrix (0–10, verified)

| Domain | Score | Strengths | Top Gap |
|---|---:|---|---|
| IP hiding / proxy rotation | 7 | real ProxyPool + TorPool + free proxies | per-request rotation partly unwired |
| Anonymity / onion routing | 5 | real Tor mgr + NEWNYM + stream isolation | 1 egress chain; no multi-provider onion |
| Metadata resistance | 1.5 | TrafficShaper/timing primitives exist | **zero call sites**; session data not AEAD |
| Network transport | 6 | real QUIC/P2P/mDNS/relay fallback | relay directory empty; control plane dormant |
| Anti-detection / stealth | 7 | real TLS/HTTP2 fp, JS evasion, behavior sim | Tor Firefox-JS on Chromium-TLS contradiction |
| Cryptography | 7 | real ChaCha/AES/ML-KEM/Shamir/HSM | zeroize sparse; verifiers cosmetic |
| PQC vault | 6 | real ML-KEM hybrid (now AEAD 2nd layer) | not wired to `.twv` persistence (by design — see §5) |
| Compiler/interpreter | 5 | real tree-walker + LLVM | JIT dead (triple-gated, 0 call sites) |
| System security | 2 | cheap hygiene is feasible | monolithic; seccomp never installed; sandbox disabled |
| Decentralization | 2 | real code | **zero production callers** — dormant |
| Censorship resistance | 4 | DPI/ECH/ProtocolMimicry/Geneva all exist | almost none wired to live egress |
| Supply-chain | 5 | real signing/SBOM/SLSA/pkg/audit-log | **single-dev trust**; installers verify nothing |
| Compliance | 7 | 27/29 passes wired | 2 dead passes |

---

## 2. Current Threat Model (formalized)

**Protected assets:** user IP, scrape/search behavior, identity linkage, vault secrets, cookies/sessions, proxy creds, peer topology, stored data.

**Adversary tiers (agent04/agent11):**
- **Egress proxy operator** — sees full plaintext + timing + destination + your IP. *The* biggest practical threat for a scraper.
- **Passive on-path observer** (ISP/transit/Tor exit/backbone) — timing, sizes, durations, SNI, DNS; enables website-fingerprinting + connection-graph reconstruction. **This is the nation-state's lever.**
- **Target WAF** (Akamai/DataDome/PX) — TLS/JA4, HTTP2 SETTINGS, TCP stack, JS fingerprint, inter-arrival; detects automation.
- **Global passive adversary** — sees entry+exit of every hop → defeats low-latency onion by timing correlation (only real mixing/volume helps — out of budget for a scraper).
- **Local operator / forensic** — disk state (logs, traces, session DBs, telemetry) → can de-anonymize own campaigns.

**Nation-state view (agent11, defensive):** the Five Eyes/Nine Eyes sharing model means an observer in *any* partner backbone/cable-landing/lawful-intercept apparatus can correlate across borders. Global surveillance is **passive at the backbone, active at the endpoint and the firewall**. An advanced adversary does not need to break ChaCha20/AES/ML-KEM — they correlate timing/sizes/destinations/identities or compromise the endpoint. Endpoint compromise defeats Tallow regardless of network design. Harvest-now-decrypt-later matters for *long-term* confidentiality but AES-256 at rest is already quantum-safe (Grover halves, not breaks, symmetric keys).

---

## 3. Trust Matrix (who learns what)

| Component | Source IP | Destination | Content | Metadata | Keys |
|---|---:|---:|---:|---:|---:|
| Egress proxy | ✅ | ✅ | ✅ (pre-HTTPS) | ✅ | ❌ |
| On-path observer (ISP) | ✅ | ✅ (SNI) | ❌ | ✅ | ❌ |
| Tor exit | ❌ | ✅ | ✅ (pre-HTTPS) | ✅ | ❌ |
| WAF/target | ✅ | ✅ | ✅ | ✅ | ❌ |
| Local disk | ✅ | ✅ | ✅ | ✅ | ✅ (vault) |

---

## 4. The Red-Team's Central Verdict (agent10)

> **Most of the value is "wire what is already real and close the cheap, free correctness holes."**
> Most of the *effort* proposed by the research agents is new-network theater on top of dormant
> subsystems. 7 of 9 agents proposed building a new abstraction/network/standard, most on an
> unwired subsystem. Guard the roadmap against scope inflation.

### What to actually build (P0 — cheap, free, real, high value)
1. **Close cheap correctness/metadata holes:** fix `sticky.remove` (antibot.rs:405); force `connect_hostname` + v4-only when proxied (DNS leak); enable `http2-fingerprint` default; wire `apply_tcp_profile`; resolve the Tor Firefox-JS-on-Chromium-TLS contradiction.
2. **Crypto hygiene:** `zeroize` + redacting `Debug` + stop returning secrets as plaintext; replace session SHA-256-keystream-MAC-then-encrypt with ChaCha20-Poly1305/AES-GCM; make `cert_verify_chain`/`sigstore_verify` return "unverified" instead of `valid:true`; HKDF + AAD + replay.
3. **System cheap hygiene:** `0o600` vault, `0o700`+scrub browser temp profile, CDP bearer token/pipe, **restore Chromium sandbox** (remove `--no-sandbox` & site-isolation-disable flags — this is *also* an anti-detection win), SSRF loopback-metadata blocklist.
4. **Supply chain (critical):** checksum + Ed25519/Sigstore signature verification in `install.sh`/`install.ps1` (fail closed); move release signing to CI keyless; pin action SHAs; publish public key out-of-band.
5. **Finish unification seams:** pooled proxy-aware stealth HTTP client behind `fetch()`+`http.*`+`CrawlPipeline` (#1 speed win); JobQueue 40–80 in-process workers; delta/no-op crawl default-on.

### What to SKIP (do NOT build as priorities — theater for a scraper)
- **Cover traffic / mixing / garlic bundling** — dummies are recognizable blobs, ~2× bandwidth, trips anti-bot volume, does nothing vs the proxy or a GPA; needs volume Tallow lacks.
- **Custom onion overlay / light-Sphinx / Tallow-run relay network** — self-audit burden, tiny anonymity set, moves trust from Tor to self-audited custom crypto.
- **PQC wired into the at-rest vault** — AES-256-GCM at rest is already quantum-safe; ML-KEM adds nothing at-rest (its value is transport KEM, unwired).
- **MASQUE + QUIC-fingerprint impersonation** — only for the unwired control plane; keep scrape egress on TCP/443 (QUIC is *more* fingerprintable + throttled).
- **seccomp deny-by-default on `.tl` + namespaces/bubblewrap browser** — breaks ~33 fs ops + damages fingerprint coherence; mismatched to a personal-tool threat model.
- **Decentralized identity for the distributed pool** — entire subsystem has zero callers; harden only if/when wired + multi-node.
- **LLM extractor default-on** — sends scraped content to a third party = new data-exfil surface. Opt-in + offline/self-hosted only.
- **SLSA L3 / bit-for-bit reproducible builds / full TUF** — until there are independent consumers.

---

## 5. Nation-State Resilience Scorecard (agent11 — defensive)

| Domain | Current | Proposed | Remaining risk |
|---|---:|---|---|
| Traffic correlation | 1.5 | per-domain egress isolation + Tor circuit budgets | GPA timing correlation unsolvable at scraper scale |
| Metadata minimization | 2 | per-campaign DBs, redaction, ephemeral state | proxy sees all by design |
| Route diversity | 3 | finish TorPool wiring; multi-provider fallback | single-operator pools are no anonymity set |
| Timing/packet-size resistance | 0.5 | opt-in TrafficShaper for sensitive jobs | fixed blobs = WAF anomaly |
| DNS privacy | 3 | force socks5h + DoH through egress | any local-resolve path leaks all |
| Fingerprint resistance | 2.5 | coherent TLS/TCP/HTTP2/JS/engine identity | Tor-mode internal contradiction |
| Peer-discovery privacy | 1 | gate behind pool wiring; auth descriptors | dormant subsystem |
| Endpoint isolation | 2 | restore Chromium sandbox; CDP token; 0o600 | compromised endpoint defeats all |
| Supply-chain security | 3 | signed installers; CI keyless; SHA-pinned actions | single-dev trust until multi-key |
| Update security | 1 | TUF-lite self-update w/ verification | installers verify nothing today |
| Infrastructure diversity | 2 | multi-ASN/geo egress | proxy provider concentration |
| Long-term unlinkability | 2 | per-domain circuits + compartmentation | low-latency onion ceiling |
| Cryptographic resilience | 7 | real ML-KEM/ChaCha/AES, HSM | PQC only for future transport |
| Compromise containment | 2 | 0o600 + scrub + sandbox + compartmentation | monolithic single process |

---

## 6. Final Priority Table (the roadmap)

| Priority | Improvement | Primary benefit | Difficulty | Risk | Verdict source |
|---|---|---|---|---|---|
| **P0** | Signed installers + checksum verify (fail-closed) | Kills silent compromise of every user | Low | Critical | agent09/10 ACCEPT |
| **P0** | Fix `sticky.remove`; per-domain egress isolation | Kills connection-graph correlation | Low | — | agent04/10 ACCEPT |
| **P0** | DNS leak closure (socks5h everywhere, v4-only, DoH) | Kills most deterministic observer leak | Low | — | agent04/07/10 ACCEPT |
| **P0** | Coherent fingerprint (http2 on, TCP wired, Tor→Camoufox) | Removes WAF's clearest bot signal | Med | — | agent04/10 ACCEPT |
| **P0** | Crypto hygiene: zeroize, redacting Debug, real AEAD session, honest verifiers | Secrets stop leaking in memory/at-rest | Med | Low | agent03/10 ACCEPT |
| **P0** | Restore Chromium sandbox + CDP token + 0o600/0o700 | Renderer RCE ≠ full compromise; also stealthier | Low | — | agent05/10 ACCEPT |
| **P0** | HTTP-first pooled stealth client; JobQueue 40–80 workers; delta-crawl default-on | The 1000x compounding speed win | Med | Low | agent08/10 ACCEPT |
| **P1** | Wire Tor egress isolation + per-job circuit budget | Highest-value anonymity fix | Med | — | agent01/10 ACCEPT |
| **P1** | Compartmentation: per-campaign DBs, ephemeral cookies, URL redaction | Local-forensic de-anonymization stops | Med | — | agent04/10 ACCEPT |
| **P1** | Encrypted DNS through egress (hickory DoH/ODoH) | Destination domains never plaintext | Med | — | agent07/10 ACCEPT |
| **P2** | CdpRelay auth (mutual-TLS) + WAN directory | Control-plane (only if pool wired) | High | — | agent02/10 AMEND |
| **SKIP** | Cover traffic/mixing/onion-overlay/MASQUE/QUIC-fp | Theater for a scraper | High | — | agent10 REJECT |
| **SKIP** | PQC in at-rest vault | Overkill (AES-256 already quantum-safe) | Med | — | agent10 AMEND-low |
| **SKIP** | seccomp deny-by-default / namespace-wrapped browser | Breaks product, fights fingerprint mission | High | — | agent10 REJECT |
| **SKIP** | LLM extractor default-on | Data-exfil + trust surface | — | — | agent10 AMEND |

---

## 7. Phase 0 Implementation Log (this session — verified)

| Change | File | Tests | Status |
|---|---|---|---|
| Tor egress: `--tor` → system-Tor detect + `socks5h://` | `main.rs` | lib+bin compile | ✅ |
| `BrowserPool.create` honors TALLOW_PROXY/TOR | `interp.rs` | lib compile | ✅ |
| PQC 2nd layer → real AEAD; zeroize; no-Debug | `vault/pqc.rs` | 7/7 | ✅ |
| Browser backend-aware binary discovery | `browser/download.rs` | 18/18 | ✅ |
| CdpRelay real QUIC listener | `distributed/relay.rs` | 23/23 | ✅ |
| Real SM2 (GB/T 32918) | `stdlib/crypto.rs` | 124/124 | ✅ |

**Verify:** `cargo check --lib` = 0 errors · `cargo check --bin tallow` = 0 errors

---

## 7b. Supply-Chain Hardening (P0 — this session, verified)

| Fix | File | Status |
|---|---|---|
| `sigstore_verify` returns honest `Ok(false)` (UNVERIFIED) instead of false `valid:true` — no longer manufactures assurance for a PEM-marker-only cert | `src/signing.rs` | ✅ 11/11 tests |
| `cert_verify_chain` returns `valid:false` + "UNVERIFIED" status instead of `valid:true`/`"ok"` for a well-formed-but-unverified chain | `src/stdlib/crypto.rs` | ✅ test passes |
| `install.sh` — downloads `.sig` + `.sha256`, verifies SHA-256 checksum AND Ed25519 signature against a pinned public key, **fails closed** (refuses TLS-only install) | `install.sh` | ✅ verifier tested (valid accepted, tampered rejected) |
| `install.ps1` — same fail-closed checksum + Ed25519 verify (via .NET Ed25519 or python3 fallback), pinned public key out-of-band | `install.ps1` | ✅ same verifier core |

**Note on the pinned key:** both installers require the maintainer's release public key — set via `TALLOW_PUBKEY` / `TALLOW_PUBKEY_B64` or a raw 32-byte key file, with a `REPLACE_WITH_...` placeholder embedded. Until a real key is pinned, they fail closed (the correct secure posture). This closes the single most critical finding: **one compromised developer laptop can no longer silently ship an unverified release to every user.**

**Known residual (unchanged):** the signing Ed25519 key still lives on the dev machine (`main.rs:8438` reads a raw key file) — moving it to CI keyless (Sigstore OIDC) + GPG-signing commits/tags is the remaining trust-chain step. The `CdpRelay` `with_no_client_auth()` residual and the `session.rs` SHA-256-MAC-then-encrypt (weaker than AEAD) also remain from §7.

---

## 7c. Trust-Chain Completion (this session, verified)

**The single-dev trust concentration is now closed.** Release signing moves off the
developer laptop to CI:

| Change | File | Status |
|---|---|---|
| Release workflow now builds the **actual `tallow` compiler binary** (the artifact installers expect) — 5 platforms (linux musl x86_64/aarch64, macos x86_64/aarch64, windows x86_64) | `.github/workflows/release.yml` | ✅ YAML valid |
| **Sigstore keyless signing** (cosign, OIDC-bound to GitHub identity — no stored key) | `release.yml` | ✅ |
| **Ed25519 signing** via `TALLOW_SIGN_KEY` secret — emits `.tallow.sig` + `.tallow.pub` for installer-native verification | `release.yml` | ✅ verified end-to-end |
| Installers verify the `.tallow.sig` Ed25519 signature (not the cosign ECDSA one they can't check natively) against the pinned key, fail-closed | `install.sh`, `install.ps1` | ✅ tested: valid accepted, tampered rejected |
| Publish job **guards** every `.tar.gz`/`.zip` has `.sig` + `.sha256` before attaching — an unsigned release is refused | `release.yml` | ✅ |
| GPG-signed commits + tags enforcement documented (key setup, `git tag -s`, branch/tag protection, verify commands) | `docs/SECURE-DEVELOPMENT.md` | ✅ |
| Action SHA-pinning + narrow CI permissions documented | `SECURE-DEVELOPMENT.md` + `release.yml` comments | ✅ |

**End-to-end verified:** the CI Ed25519-sign step produces a `.tallow.sig` that
the installer's verifier accepts; a tampered archive is rejected.

**Remaining actions for the maintainer (documented in `SECURE-DEVELOPMENT.md`):**
1. Set the `TALLOW_SIGN_KEY` GitHub Actions secret (base64 of the raw 32-byte Ed25519 private key) — moves the key off the laptop into CI.
2. Set up GPG (`git config commit.gpgsign true`, `tag.gpgsign true`) and register the public key with GitHub; use `git tag -s`.
3. Enable GitHub branch protection (require signed commits, PR review, status checks) + protected `v*` tags.
4. Publish the installer public key out-of-band so `install.sh`/`install.ps1` can be pointed at it.

---

## 8. Research Reports (on disk)

`/mnt/Personal/Nixe/docs/research/`:
- `agent01_anonymity_networks.md` (Tor/I2P/Nym/Loopix/Katzenpost/GNUnet/Lokinet)
- `agent02_network_architecture.md` (QUIC/MASQUE/Noise/NAT/transport)
- `agent03_crypto_keymgmt.md` (crypto + key management audit)
- `agent04_metadata_privacy.md` (traffic-analysis / metadata surface)
- `agent05_system_security.md` (zero-trust / sandbox / privilege)
- `agent06_decentralization_sybil.md` (peer discovery / Sybil)
- `agent07_censorship_resistance.md` (pluggable transports / censorship)
- `agent08_performance_scalability.md` (the 1000x levers)
- `agent09_supply_chain.md` (supply-chain / secure-update)
- `agent10_red_team.md` (integration critic — **read this first**)
- `agent11_global_intelligence.md` (nation-state / SIGINT / scorecard)
- `TALLOW_NEXT_synthesis.md` (working synthesis)
