# Tallow 1000x Upgrade Plan — Adversary-Tradecraft-Informed

> How to upgrade Tallow (the language, compiler, runtime, stealth engine, and egress) to be
> 1000x greater in every spec/feature — **informed by the same adversary-intelligence research
> that drives Omnix**.
>
> **The dual payoff:** the adversary research (state agencies, mercenaries, blackhat, exploit
> market, OPSEC evasion) tells Omnix what to DETECT and tells Tallow what to STOP DOING.
> Every documented detection `tell` that survives an actor's OPSEC is a fingerprint leak Tallow
> must eliminate from its own morphing engine.

---

## 0. The core insight (mirrors Omnix)

Omnix and Tallow are **two sides of the same coin**. The adversary-tradecraft research produces
one set of "detectable signals" that survive even sophisticated OPSEC. Omnix *scores* those
signals; Tallow must *eliminate* them from its own traffic. So the research gives Tallow a
**precise, adversary-grade leak list** — not generic "be stealthier," but "here are the exact
inconsistencies that catch NSA/mercenary/blackhat-grade actors, and here is how to not have them."

This section is now complete with the concrete signals from the adversary-intel research wave
(`docs/research/adversary-intel/`, all 10 reports verified). The reconciled master feature list is
`omnix/docs/architecture/adversary-detection-signals.md`. **Tallow must eliminate every one of
these from its own traffic.** The most important, per adversary class:

**The leak list (what Tallow must NOT leave):**
- **Session-integrity leaks** (mercenaries/IABs, `session_cloning`): a Tallow browser session must
  present a fingerprint/IP/behavior *lineage* consistent with its authenticator — no cloned-session
  tells (new fingerprint on a valid cookie).
- **Device-fingerprint instability** (`fingerprint_instability`): Tallow's `StealthProfile::randomize`
  must not change device identity *mid-session* without a clean lifecycle — fingerprint drift is a
  rootkit/RAT tell.
- **Cross-layer inconsistency** (`cross_layer_fp_sync`): the exact thing `fingerprint_coherence`
  exists to prevent; the known **Tor-mode Firefox-JS-profile-on-Chromium** contradiction is a live
  violation of this.
- **Temporal regularity** (`interarrival_dist`, `think_typing_dist`): Tallow's `behavior.rs` already
  does bezier/gaussian; must verify human-scale *variance*, not perfect timing.
- **Prep-infrastructure residue** (`c2_beacon_pattern`, `bulletproof_asn`): Tallow's egress must not
  cluster on known-bad ASNs or high-port beaconing patterns.
- **Population-level correlation** (`global_op_sync`, `device_id_overlap`, `hub_spoke_topology`):
  the hardest to fake — Tallow's multi-instance runs must not share device/IP/payment fingerprints
  in a way that creates a fraud-graph cluster.

---

## 1. Verified Tallow current state (the baseline)

From live codebase inspection (Aug 2026):

**Compiles clean** (`cargo check --lib` → 0 errors, 80 warnings).

### 1.1 Real & wired (the crown jewels)
- **Stealth engine** (`src/browser/`): `stealth.rs` v1-v3 (StealthProfile, canvas_evasion_script, randomize), `behavior.rs` (PersonaBehavior, bezier mouse, gaussian typing, scroll momentum), `fingerprint_coherence.rs` (CoherenceValidator, generate_coherent_profile, auto_fix_profile), `slider_captcha.rs`, `http2_fingerprint.rs`, `network_stealth.rs`, `dpi_bypass.rs`, `tor_stealth.rs`.
- **Egress**: TorPool (real Tor daemons + NEWNYM + per-domain IsolateSOCKSAuth), ProxyPool (6 tiers, health, sticky, IP-reputation screening), residential/mobile adapters (IPRoyal/Oxylabs/BrightData), `tallow-net` (QUIC, P2P/STUN, DoH, SOCKS5h remote-DNS).
- **Language/compiler**: lexer/parser/typeck/codegen/interp, LLVM + Cranelift JIT backends, 29 compliance passes, hot reload, actor runtime.
- **Stdlib**: 100 modules (crypto/PQC, jwt, oauth, turnstile, captcha, cookie_jar, rate_limit, agentic, azure_*).
- **Crypto**: full PQC suite (ML-KEM, ML-DSA, SLH-DSA, FALCON), PASETO v4, HSM PKCS#11, sigstore signing.

### 1.2 Known gaps / dead code (the upgrade surface)
- **Orphaned stdlib modules** — `fingerprint`, `tls_profile`, `captcha`, `turnstile`, `rate_limit`, `scenarios`, `extract` exist but are NOT wired into `stdlib/mod.rs` dispatch (interp handles some inline).
- **`http2-fingerprint` cargo feature OFF by default** — real HTTP/2 fingerprints exist but default path is HTTP/1.1.
- **`traffic_analysis.rs` (TrafficShaper) dead** — zero callers.
- **`network_stealth.rs::apply_tcp_profile` dead** — zero callers.
- **Tor mode ships Firefox JS profile on Chromium engine** — internal fingerprint contradiction (a documented detection tell!).
- **`antibot.rs:405` deletes the sticky session every call** — defeats per-domain stickiness.
- **Cranelift JIT + LLVM are dead code** (not in lib.rs / feature-gated).
- **Recursive interpreter stack overflow** — needs VM trampoline.
- **DPDK stub; CdpClient::connect_pipe unimplemented**.
- **Hardcoded credentials (BLK-015), Debug-leak (BLK-016), dummy PAKE (BLK-017).**
- **19 stale `E:\Nixe\` paths in docs.**

---

## 2. The 1000x upgrade dimensions (each mapped to a research arm)

> Filled with concrete adversary-informed requirements from the research wave
> (`docs/research/adversary-intel/01–09` + `10_detection_synthesis`). Verified against
> `docs/architecture/adversary-detection-signals.md`.

### D1 — Stealth / anti-detection engine (the core)
**Informed by:** `1_five_eyes`, `2_other_states`, `5_exploit_market`, `7_opsec_evasion`.

Goal: eliminate every documented detection `tell`. Concrete targets:
- **Fix the Tor-mode internal contradiction** (Firefox JS profile on Chromium engine) — a
  documented cross-layer fingerprint inconsistency (`cross_layer_fp_sync`) that
  `fingerprint_coherence` exists to catch. P0.
- **Wire `http2-fingerprint` by default** — modern detection (DataDome, Akamai) is HTTP/2-native;
  shipping HTTP/1.1 is itself a tell (`http2_ordering_fp`).
- **Wire `TrafficShaper` + `apply_tcp_profile`** — timing/transport normalization is what the
  metadata-aware defenders (GCHQ TEMPORA lesson: metadata leaks more than content) catch.
- **Apply the "third-party correlation backdoor" lesson** (GCHQ KARMA POLICE / OPTIC NERVE) —
  Tallow's traffic must strip/present consistent third-party requests, never leak identity via a
  tracking pixel (`cross_provider_reconcile`).
- **Persona hygiene / attribution dilution** — the 5-Eyes tradecraft pattern (Vault 7 Marble):
  internally consistent, mutually isolated personas; decouple persona/transport/orchestration
  identity so burning one cannot link the fleet.
- **Temporal human-scale variance** — verify `behavior.rs` produces human *variance* (heavy-tailed
  inter-arrival, think-time jitter), not perfect timing (`interarrival_dist`, `think_typing_dist`).
- **Fingerprint lifecycle control** — `StealthProfile::randomize` must only rotate identity at
  clean session boundaries, never mid-session (`fingerprint_instability`).

### D2 — Egress / IP-hiding
**Informed by:** `4_blackhat`, `6_state_scaling`, `7_opsec_evasion`.

Goal: defeat IP-reputation, correlation, and metadata analysis. Concrete targets:
- **Fix the `antibot.rs` sticky-session deletion bug** (defeats per-domain stickiness). P0.
- **Wire the mobile/residential tiers into the live path** — Tor/datacenter fail
  IP-reputation on PerimeterX/Akamai (`egress_ip_class`); the residential/mobile adapters
  (IPRoyal/Oxylabs/BrightData) are real but under-wired.
- **Avoid known-bad ASN clustering** — `bulletproof_asn`, `anon_net_member`: screen egress against
  known-bad ASNs and avoid high-port/randomized-subdomain beaconing patterns (`c2_beacon_pattern`).
- **Population-level anti-correlation** — `global_op_sync`, `device_id_overlap`, `hub_spoke_topology`:
  multi-instance runs must not share device/IP fingerprints in a way that creates a fraud-graph
  cluster (the single hardest-to-fake signal per the research).
- **Correlation hardening** — the "disposability & self-erasure" + "control-plane/data-plane
  separation" patterns (NSA QUANTUM/TURBINE): short-lived tokens, ephemeral contexts.

### D3 — Language / compiler
**Informed by:** `7_opsec_evasion`, plus existing 01_language.json.

Goal: a compiler that can express and enforce stealth invariants. Concrete targets:
- **Fix the recursive interpreter stack overflow** (VM trampoline). P0.
- **Wire Cranelift JIT + LLVM** (real backends, currently dead).
- **Emit privacy/opsec annotations into compiled output** (the 29 compliance passes exist;
  make them enforceable in compiled code, not lint-only — the `*_pass.rs` are currently linters).

### D4 — Network / transport (tallow-net)
**Informed by:** `6_state_scaling`, `5_exploit_market`.

Goal: resilient, low-signature transport. Concrete targets:
- Wire TrafficShaper (timing/packet-size normalization) — dead code today.
- Harden QUIC/HTTP3 + transport fingerprint consistency (`tls_ja4_anomaly`, `tcp_os_fp_mismatch`).
- Anti-fingerprint transport (JA3/JA4 randomization consistent with the profile — never randomize
  transport independently of the declared browser, which would create a cross-layer mismatch).

### D5 — Anti-fraud / account / identity (new surface)
**Informed by:** `8_financial_fraud`, `3_mercenaries`.

Tallow can add a fraud-detection module (not just evasion): account-farming detection
(`device_id_overlap`, `hub_spoke_topology`), synthetic-identity markers (`synthetic_identity_check`),
MFA-bypass patterns (`mfa_bypass_pattern`) — reusing the exact signals Omnix scores, so Tallow
becomes a fraud-detection toolkit too. This flips Tallow from "morpher" to "morpher + scorer."

### D6 — Supply-chain / release integrity
**Informed by:** `9_supply_chain_insider`.

Close the supply-chain gaps against the documented attack patterns (SolarWinds-style signed-build
tamper, dependency confusion, CI-credential compromise): installer checksums, key-pinning,
sigstore-verify depth (chain/SCT/Rekor, not just hash+PEM), TUF-lite self-update, author-key pinning.

### D7 — Compliance / OPSEC annotations
**Informed by:** `7_opsec_evasion`.

Make the 29 compliance passes runtime-enforceable (not just compile-time linters): real seccomp
(partially done), runtime sandbox, auto-erasure, consent enforcement, timestomping-aware audit
trails (`absence_cascade`, `timestomping` tells from the OPSEC research).

### D8 — Session integrity & anti-cloning (NEW from research)
**Informed by:** `3_mercenaries` (session cloning is the top mercenary/IAB signal).

Tallow's browser sessions must present a **lineage-consistent identity** (cookie → device
fingerprint → IP → behavior → time-of-issuance all reconcile), never a cloned-session tell.
This is both a stealth requirement (don't look like a cloned session) and, extended, a product
feature (detect cloned sessions in target accounts).

---

## 3. Prioritization (P0 → P3)

| Priority | Dimension | Concrete fixes | Why first |
|---|---|---|---|
| **P0** | D1 stealth core | Tor-mode contradiction, http2 default, wire TrafficShaper/apply_tcp_profile, sticky-session bug, temporal variance, fingerprint lifecycle | These are documented detection tells Tallow currently ships |
| **P0** | D3 compiler | Interpreter stack overflow | Crashes; blocks everything |
| **P1** | D2 egress | Wire residential/mobile into live path, avoid bad-ASN clustering, population anti-correlation | Defeats IP-reputation + fraud-graph clustering on hard targets |
| **P1** | D6 supply-chain | Installer checksum, key pinning, sigstore depth, TUF | Closes documented compromise vectors |
| **P1** | D8 session integrity | Lineage-consistent sessions, anti-cloning | Top mercenary/IAB signal |
| **P2** | D4 transport | TrafficShaper, transport fingerprint consistency | Normalize metadata |
| **P2** | D7 compliance | Runtime-enforceable passes, timestomping-aware audit | Real enforcement, not lint |
| **P3** | D5 anti-fraud | Fraud-detection module (account farming, synthetic ID, MFA bypass) | New market surface; flips Tallow to morpher+scorer |
| **P3** | D3 wiring | Wire Cranelift/LLVM | Performance/scale |

---

## 4. Verification approach (mirrors Omnix)

- Each fix verified with `cargo check --lib` + targeted tests (per tallow-codebase skill).
- **Adversary-vs-Tallow self-test loop:** run the same Tallow morphing engine against Tallow's
  own traffic through an Omnix-style detector to measure residual leak. The documented
  "detectable signal" tables from the research become the test assertions.
- Dead-code check: confirm each "wired" module is in `mod.rs`/`lib.rs` and has runtime callers.
- The blocker register (`docs/mega/tallow-1000x-blocker-register.md`) is the tracking authority.

---

## 5. Research → dimension map (to be completed on wave return)

| Research report | Feeds Tallow dimension |
|---|---|
| `1_five_eyes.md` | D1 (persona hygiene, third-party correlation), D2 |
| `2_other_states.md` | D1, D7 |
| `3_mercenaries.md` | D5, D1 |
| `4_blackhat.md` | D2 (infra patterns), D5 |
| `5_exploit_market.md` | D1, D4 |
| `6_state_scaling.md` | D2, D4 |
| `7_opsec_evasion.md` | D1, D3 (annotations), D7 |
| `8_financial_fraud.md` | D5 |
| `9_supply_chain_insider.md` | D6 |
| `10_detection_synthesis.md` | D1 (the master leak list) |

---

*Grounding: live codebase inspection (Aug 2026), `tallow-codebase` + `tallow-proxy-architecture` +
`tallow-security` skills, `artifacts/tallow_upgrades/`, and the blocker register. The
adversary-specific requirements will be filled from `/tmp/omnixintel/` when the wave returns.*
