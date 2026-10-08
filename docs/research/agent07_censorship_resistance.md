# Tallow — Censorship-Resistance & Transport-Agility: Research Report

**Agent:** agent07 (censorship resistance / transport agility / protocol obfuscation)
**Date:** 2026-08-15
**Scope:** How easily Tallow's outbound traffic can be recognized, classified, fingerprinted,
throttled, blocked, reset, or filtered — and the defensive architecture to make it resistant.
Covers pluggable transports, protocol agility & negotiation, traffic mimicry (risks + limits),
domain fronting (history + constraints), bridges / alternate bootstrap, packet-shape resistance,
TLS-fingerprint considerations, ECH / Encrypted ClientHello (RFC 9250) where deployable, and
encrypted DNS. **Defensive only** — hardening Tallow against network censorship, not evasion of
lawful investigation.
**Method:** Read-only source audit of `/mnt/Personal/Nixe` (each claim cites `file:line`) grounded in
`docs/mega/tallow-1000x-upgrade-2026/GROUND-TRUTH.md`, plus external primary sources (Tor Pluggable
Transport Specification v1, obfs4/ScrambleSuit, Shadowsocks-Rust, V2Ray/Xray/Reality, trojan,
ECH RFC 9250, Cloudflare/Firefox ECH deployment notes, MITRE T1090.004, domain-fronting history).
**Classification legend:** REAL = verified implementation · STUB = placeholder/honest "not built"
· UNWIRED = compiled + declared but no production caller · GATED = behind a Cargo feature/env.
**Resilience grading:** 🟢 resilient/maintainable · 🟡 fragile (breaks when censors adapt) ·
🔴 very fragile (easily fingerprinted once the trick is known).

---

## 1. Executive Summary

Tallow already ships a **surprisingly complete stealth *stack*** — browser-grade TLS/JA4
impersonation via `wreq`/BoringSSL (`src/stdlib/stealth_http.rs`, default-on via Cargo
feature `stealth-http`, `Cargo.toml:190`), a unified proxy-aware stealth HTTP client
(`src/stdlib/http.rs:425-522`, honoring `TALLOW_PROXY`/`TALLOW_TOR` via
`detect_proxy_url()`), real `ProxyPool`/`ProxyIntelligence`/`free_proxies`, real
`TorPool`/`TorManager` with circuit rotation (`src/tor/pool.rs`), a DPI-bypass module
(`src/browser/dpi_bypass.rs`) with XTLS-Vision-style TLS-hello fragmentation, an ECH
fetcher, a ProtocolMimicry engine, and a Geneva-style strategy evolver. **However, almost
none of the censorship-specific machinery is wired into the live egress path.** The
critical finding is that `dpi_bypass.rs` is declared (`src/browser/mod.rs:100`) but its only
external consumer is `autonomous.rs:17` (anti-bot challenge *detection*, not bypass);
`fetch_ech_config`, `ProtocolMimicry`, `DpiBypassStrategy`, `execute_strategy`, and
`GenevaStrategy` have **zero callers** — REAL but UNWIRED. Meanwhile `fetch()`
(`src/interp.rs:3341-3431`) remains **barebones** (throwaway agent, no stealth, no proxy),
and the **DNS path leaks**: A/AAAA resolution uses the system resolver
(`src/browser/network_stealth.rs:223`), which a censor can observe, poison, or split-horizon,
while DoH is used *only* to fetch ECH configs (`src/browser/dpi_bypass.rs:387`).

**Bottom line:** Tallow's censorship posture today is "strong per-connection TLS mimicry over
whatever proxy/Tor the operator configures, with a DNS control-plane leak and a disconnected
obfuscation toolbox." The highest-leverage, most maintainable work is (1) **plug encrypted DNS
into the same egress channel as the data** (closing the one consistent observer leak), (2)
**define a CensorshipTransport trait and route the unified HTTP/fetch egress through it**, (3)
**wire Tor + obfs4 bridges through the existing (real) TorPool**, (4) **make transport
negotiation an agility/fallback chain**, and (5) **wire the already-built ECH fetcher into the
stealth client** with per-network policy. Packet-shape tricks (fragmentation, IAT shaping) and
domain fronting are documented as fragile, last-resort measures, not primary defenses.

---

## 2. How Tallow Traffic Is Recognized Today (Threat / Classifiability Analysis)

A censor or DPI sits on the path and can observe five signal surfaces. Current Tallow status per surface:

| Signal surface | Current Tallow status | Verdict |
|---|---|---|
| **1. DNS queries** (UDP 53 / DoH) | System resolver for A/AAAA (`network_stealth.rs:223`, `happy_eyeballs_connect_family`); DoH *only* for ECH config fetch (`dpi_bypass.rs:387-401`). | 🔴 **Leak / easily blocked.** Censor sees, poisons, or split-horizons every destination domain. |
| **2. TLS ClientHello / JA4** | Strong: wreq/BoringSSL browser impersonation (default on), `tls_profile.rs` JA4 list, version-coherent UA. | 🟢 **Good** — matches real browsers. Main residual risk is *coherence* when combined with fragmentation (see §7). |
| **3. HTTP/2 + HTTP layer** | ureq/wreq unified; `http2_fingerprint.rs` exists. Browser-accurate H2 settings in profiles. | 🟢 **Good** once `stealth-http` is on (it is, by default). |
| **4. IP / geolocation / hosting** | `ProxyPool` tiered fallback (Mobile/Residential/Isp/Datacenter/Tor/Direct, `proxy.rs:26-39`), `proxy_intelligence` ASN scoring, `ipv6_pool`. | 🟢 **Good** operational diversity, but Tor exits and datacenter IPs are commonly blocked. |
| **5. Packet shape / timing (IAT, MTU, TCP opts)** | `TcpProfile` TTL/window/scale (`network_stealth.rs:9-58`), `NetworkTuner` sysctls (`:113`), `TlsFragmenter` (`:321`), DPI strategy engine (`dpi_bypass.rs`). | 🟡 **Fragile.** Mostly UNWIRED; fragmentation can *break* the TLS-fingerprint coherence §7 builds. |

**What a censor can do today, trivially:** block the Tor guard IPs in `--tor` (hardcoded
`socks5://127.0.0.1:9050`, GROUND-TRUTH §2.4), block datacenter/known proxy ASNs, and
**poison/observe DNS for every target** — because DNS does not ride the obfuscated path. That
last point is the single most deterministic way to recognize/block Tallow: before any stealth
TLS handshake, the *destination domain* is visible in plaintext DNS.

---

## 3. Verified Baseline (file:line)

| Component | Verdict | Evidence |
|---|---|---|
| wreq/BoringSSL browser-impersonated TLS client | **REAL, default-on** | `src/stdlib/stealth_http.rs:43`; `Cargo.toml:190` (`default=["stealth-http"]`) |
| Unified proxy+stealth HTTP (ureq+wreq combined) | **REAL** | `src/stdlib/http.rs:417-522` (wreq + `detect_proxy_url()`); header comment `stealth_http.rs:10-14` |
| `fetch()` | **BARE-BONES** | `src/interp.rs:3341-3431` — throwaway agent, **no proxy, no stealth, no PT** |
| ProxyPool tiered fallback + auth (residential/mobile) | **REAL** | `src/browser/proxy.rs:26-112` (`ProxyTier`, `ProxyEntry::with_auth`) |
| Proxy intelligence (ASN scores, block history) | **REAL** | `src/browser/proxy_intelligence.rs` (200+ ASN DB, IPQS/ipinfo) |
| TorPool / TorManager / circuit rotation / stream isolation | **REAL, UNWIRED egress** | `src/tor/pool.rs:47-155`; `attach_browser`/`fresh_circuit` have **zero callers** (GROUND-TRUTH §2.4); `--tor` hardcodes local SOCKS (`main.rs:5716`) |
| DPI-bypass module (fragmentation, mimicry, ECH, Geneva) | **REAL, UNWIRED** | `src/browser/mod.rs:100`; **only** consumer is `autonomous.rs:17` (challenge *detection*) |
| ECH fetcher (DoH HTTPS-record → EchConfig) | **REAL, UNWIRED** | `src/browser/dpi_bypass.rs:325-457` |
| TLS fingerprint profiles (JA4, cipher/H2) | **REAL** | `src/stdlib/tls_profile.rs:47-142` |
| TCP fingerprint (TTL/window/scale) + sysctl tuner | **REAL** | `src/browser/network_stealth.rs:9-179` |
| TLS ClientHello fragmenter (XTLS-Vision style) | **REAL** | `src/browser/network_stealth.rs:321-391` |
| Peer `Transport` trait + `negotiation` (QUIC/TCP/WebRTC) | **REAL (P2P, not egress)** | `crates/tallow-net/src/transport/mod.rs:47`, `negotiation.rs:7-14` |
| Encrypted DNS as the egress data-plane | **ABSENT** | DNS uses system resolver (`network_stealth.rs:223`) |

---

## 4. Topic Deep-Dives

Each item: **Existing Tallow state · Problem · Proposed architecture · Integration point/file ·
Dependencies · Privacy+security effect · Tradeoffs · Migration difficulty · Validation.**

### A. Censorship Transport Abstraction (the umbrella)

- **Existing state:** `tallow-net` has a `Transport` trait (`crates/tallow-net/src/transport/mod.rs:47-56`) but it is a **P2P/relay** abstraction (framed, `connect(SocketAddr)`), *not* an outbound egress abstraction. HTTP egress goes straight through `ureq`/`wreq` to a `ProxyEntry` URL (`src/stdlib/stealth_http.rs:43`). There is **no pluggable-transport seam on the client path**.
- **Problem:** Every censorship technique (obfs4, Shadowsocks, trojan, domain fronting, bridges) needs a uniform place to intercept the outbound stream. Without it, each technique re-implements connection handling and cannot be composed with the existing proxy/Tor logic.
- **Proposed architecture:** Introduce `CensorshipTransport` trait (in `tallow-net`, mirroring `Transport` but for egress):
  `connect(peer) -> TransportStream` where `TransportStream: AsyncRead+AsyncWrite` with a `scheme()`/`name()` for logging. Variants: `Direct`, `Proxy(ProxyEntry)`, `Tor(SocksAddr, isolate_token)`, `Bridge(PtManager, bridge_line)`, `Obfs4`, `Shadowsocks`, `Trojan`. A `TransportRouter` chooses the variant from config + network health (mirrors `ProxyPool::report_blocked`, `proxy.rs:544`). The `wreq`/`ureq` clients call the router instead of a hardcoded proxy URL.
- **Integration point/file:** new `crates/tallow-net/src/transport/censorship.rs` + `mod.rs` export; refactor `src/stdlib/stealth_http.rs:43-54` and `src/interp.rs` `fetch()` to accept a `TransportRouter`/`CensorshipTransport` instead of `Option<&str>` proxy.
- **Dependencies:** none new (reuses tokio + existing `socks5` in `tallow-net::privacy`).
- **Privacy+security effect:** Single, auditable choke point for all egress obfuscation; makes every later topic pluggable. Enables per-transport health/blaming so one detected transport doesn't sink all traffic.
- **Tradeoffs:** New abstraction layer to maintain; a thin indirection cost per connection (negligible). Must not bypass `happy_eyeballs_connect_v4` leak guard (`network_stealth.rs:201`) when proxied.
- **Migration difficulty:** 🟢 Low-medium — additive trait, existing clients keep working via a `Direct`/`Proxy` default.
- **Validation:** Unit tests asserting each variant produces a live stream to a local test server; a `TALLOW_TRANSPORT=obfs4://…` CLI smoke test; reuse `tests/proxy_layers_integration.rs`.

### B. Tor + Pluggable Transports (obfs4) & Bridges

- **Existing state:** `TorPool`/`TorManager` are **REAL** (`src/tor/pool.rs`) with `attach_browser`, `fresh_circuit`, stream isolation via `IsolateSOCKSAuth` (`:157+`), but **zero production callers**; `--tor` just points at a local SOCKS (GROUND-TRUTH §2.4, `main.rs:5716`). No obfs4/PT support.
- **Problem:** Direct Tor guards are trivially blocked (listed IPs, TLS/OR protocol fingerprint). No bridges → no bootstrap path in hostile networks.
- **Proposed architecture:** Add a `PtManager` (subprocess-based, **Tor Pluggable Transport Specification v1**: PT is a managed subprocess speaking the `PT_CLIENT_TRANSPORTS=obfs4` / `Socks5Proxy` env protocol; client connects to the PT's local SOCKS port). Options: (a) ship a bundled obfs4proxy binary (Go, prebuilt) launched per TorManager instance; (b) embed a Rust PT lib. Bridge bootstrap: a bridge pool (baked-in + operator-supplied + fetched from a bridge-distribution authority via `https` on first connect), each bridge a `bridge_line` passed to Tor via `UseBridges 1` + `Bridge obfs4 …`.
- **Integration point/file:** `src/tor/manager.rs` (spawn PT subprocess, wire `Bridge`/`UseBridges`/`ClientTransportPlugin` into torrc) and `src/tor/pool.rs` (select a bridge per circuit, `attach_browser`). Wire the existing `TorPool::attach_browser`/`fresh_circuit` into `main.rs:5716` and `pool.rs` `PoolConfig.tor_enabled` (`pool.rs:73`).
- **Dependencies:** an `obfs4proxy` binary (or `obfs4-rs` crate — **currently WIP/not production-safe**, docs.rs warns "not production ready"); `arti` (Tor-in-Rust, embeds PTs) as a longer-term embed option. Recommend subprocess obfs4proxy for now (proven, matches PT spec).
- **Privacy+security effect:** obfs4 is unguessable-padding + IAT-shaped + keyed via the bridge line; defeats IP/TLS blocking of Tor. Bridges resist guard-DB blocking. Tor Browser fingerprint already exists (`tor/pool.rs:59-64`, `tor_stealth.rs`).
- **Tradeoffs:** obfs4 traffic is statistically detectable at scale (not a cover protocol); bridge distribution is a single point of censorship pressure. Requires shipping/trusting a binary.
- **Migration difficulty:** 🟡 Medium — subprocess management + torrc wiring; Rust PT crates not ready.
- **Validation:** Integration test spawning 1 Tor + obfs4 bridge, asserting `fresh_circuit()` yields a working SOCKS proxy and an end-to-end fetch through it.

### C. Protocol Agility / Transport Negotiation

- **Existing state:** `negotiation.rs:7-14` defines `TransportProtocol::{Quic, TcpTls, WebRtc}` — for **P2P**, not egress. `ProxyPool` has a static fallback *chain* (`proxy.rs:54-63`) but it is **IP-tier** fallback, not *protocol* fallback.
- **Problem:** A censor blocks at one protocol layer (e.g., blocks QUIC/UDP, or blocks plain SOCKS, or blocks Tor). Tallow has no mechanism to try a *different transport* when one is blocked, and no learning of "this network blocks X."
- **Proposed architecture:** Extend `negotiation.rs` `TransportProtocol` with `Obfuscated`/`Pluggable` and a `TransportRouter` (from §A) that implements a **per-network fallback + learning** chain: `Direct → proxy-tier chain → Tor (plain) → Tor+obfs4 bridge → (last resort) mimicry`. On `report_blocked` (`proxy.rs` already records block history), demote that transport for the network and promote the next. Persist per-network transport blacklist (SQLite, reuse `db.rs`).
- **Integration point/file:** `crates/tallow-net/src/transport/negotiation.rs` + new `router.rs`; `src/browser/proxy.rs` `ProxyIntelligence` gains a transport-dimension; `src/stdlib/stealth_http.rs` consults the router.
- **Dependencies:** none new.
- **Privacy+security effect:** Survives single-protocol blocking; reduces operator manual intervention. Learning is defensive (self-healing), not user-tracking.
- **Tradeoffs:** More moving parts; a mis-learned block could route around a healthy transport; must bound retries to avoid amplifying fingerprint exposure.
- **Migration difficulty:** 🟡 Medium.
- **Validation:** Unit tests for negotiation preference resolution; a sim network that blocks a chosen protocol and asserts the router falls through.

### D. Traffic Mimicry — Risks & Limits

- **Existing state:** `ProtocolMimicry` enum (`dpi_bypass.rs:482-522`) models `HttpsCover`, `WebSocket`, `Grpc`, `H2Push` — **UNWIRED**. `TlsFragmenter` (`network_stealth.rs:321`) does real ClientHello splitting.
- **Problem:** Mimicry is the *most fragile* family of defenses. Recognized patterns are effectively protocol fingerprints themselves: WebSocket/gRPC "cover" traffic has identifiable handshake+header+length signatures; a censor that does active probing or statistical IAT analysis flags them. **Xray Reality** works by stealing a real site's TLS cert *without* its key (handshake against a real target, forward inner data after the outer TLS), so it genuinely looks like normal HTTPS to that site — but it requires running a server with a specific cover target and is easily burned when the cover is fingerprinted. **trojan** masquerades as TLS but has a fixed padding/magic and a known password-check; it "falls back" to a real website when the password is absent, but the passworded path is distinguishable.
- **Proposed architecture:** Treat mimicry strictly as **last-resort per-target**, not default. Design: `RealityTls` variant that performs the cert-stealing handshake (like Xray Reality) only for cover domains the operator explicitly configures; never fabricate WebSocket/gRPC covers as a general path (high detection risk). Keep fragmentation (`TlsFragmenter`) only where a specific DPI is confirmed (per-target, learned) — and **never combined with the coherent JA4 fingerprint** (see §7).
- **Integration point/file:** `src/browser/dpi_bypass.rs` (wire `execute_strategy` only behind an explicit per-target allowlist), `crates/tallow-net` Reality handshake module.
- **Dependencies:** Reality/trojan semantics are hand-rolled over rustls/tokio (or reuse a Rust VLESS/Reality crate if vetted).
- **Privacy+security effect:** When it works, cover traffic is indistinguishable from normal HTTPS. When detected (it will be once censors adapt), it is a strong identification signal — hence last-resort-only.
- **Tradeoffs:** High detection risk, high maintenance, requires operator-chosen cover targets, does not survive active probing. **🟡/🔴 fragile.**
- **Migration difficulty:** 🟡 High for Reality; 🟢 low to wire existing `execute_strategy`.
- **Validation:** Only run behind an explicit `TALLOW_MIMIC=reality:<cover>` flag; integration tests assert no mimicry is applied unless requested.

### E. Domain Fronting — History & Constraints

- **Existing state:** **None** (no domain-fronting code; `ProtocolMimicry::HttpsCover` is a static "cover domain" concept, not the SNI/Host split).
- **Problem/History:** Domain fronting sends **different domain in TLS SNI (outer, visible) vs HTTP Host (inner, encrypted)** to route via a shared CDN. **Effectively dead since 2018**: AWS CloudFront and Google (App Engine/GCS) blocked it after Signal used it in Egypt/Iran; CDNs now enforce `SNI == Host` for the served request and reject mismatches (MITRE T1090.004 documents it as a C2-cover technique a network should detect). Any remaining shared-fronting CDNs are few and censors fingerprint them immediately.
- **Proposed architecture:** **Do not invest here.** Document as a **dead technique**. If ever revisited, it requires a cooperative CDN that still allows SNI/Host divergence (rare, unreliable) and is operationally fragile.
- **Integration point/file:** none (report-only, plus a deprecation note if `HttpsCover` is ever wired).
- **Dependencies:** none.
- **Privacy+security effect:** N/A — do not rely on it.
- **Tradeoffs:** N/A.
- **Migration difficulty:** N/A.
- **Validation:** N/A. **🔴 Discard** (fragile + mostly dead).

### F. TLS Fingerprint & JA4 Considerations

- **Existing state:** Real browser profiles with JA4 + cipher/H2 coherence (`src/stdlib/tls_profile.rs`), wreq/BoringSSL impersonation default-on (`stealth_http.rs`), version-coherent `Sec-CH-UA`/UA (`tls_profile.rs:19-26`).
- **Problem:** **Coherence is the risk.** Two failure modes: (1) `TlsFragmenter`/DPI fragmentation splits the ClientHello across TCP segments — Akamai-style DPI *misses* it, but a stricter censor that **reassembles** (or that simply blocks fragmented ClientHellos, which are rare for real browsers) now flags the connection, and the JA4-based server side sees an intact-but-fragmented hello that real browsers never produce. (2) Applying fragmentation **while** claiming a coherent Chrome JA4 fingerprint is internally inconsistent and is itself a signal.
- **Proposed architecture:** **Fragment only under explicit, per-target, DPI-confirmed need, and only when the operator accepts a degraded fingerprint.** Keep the default path as a *clean, coherent* browser ClientHello. Add a coherence guard: when a `TLSProfile` is selected, do not fragment or alter the hello unless `TALLOW_FRAGMENT_DEST=…` is set for that exact host.
- **Integration point/file:** `src/stdlib/tls_profile.rs` (add a `coherent_only` flag), `src/browser/dpi_bypass.rs` `execute_strategy` gating, `network_stealth.rs` `TlsFragmenter` call sites.
- **Dependencies:** none.
- **Privacy+security effect:** Preserves the strong, real-browser JA4 posture that is Tallow's best asset.
- **Tradeoffs:** Slightly less DPI-fragmentation evasion in the default path (acceptable — that trick is fragile anyway).
- **Migration difficulty:** 🟢 Low.
- **Validation:** A `ja4` extraction test asserting the emitted ClientHello matches the profile's JA4 when no fragmentation is applied.

### G. ECH / Encrypted ClientHello (RFC 9250) — where deployable

- **Existing state:** `dpi_bypass.rs:275-457` has a complete `EchConfig` + `fetch_ech_config` (hickory DNS HTTPS-record lookup + Cloudflare DoH JSON fallback) — **REAL, UNWIRED** (no caller).
- **Problem:** SNI is the last plaintext field in the TLS handshake — it reveals the destination domain to the censor even when DNS is encrypted. ECH hides it (outer SNI = CDN cover, inner = target). **Deployability constraints (verified):** ECH is supported by Cloudflare (all plans) and Firefox (default since 119; Chrome behind a flag); **censors began blocking ECH outright in 2024** once Chrome/Firefox enabled it on Cloudflare-fronted sites — so it is not a universal win. The **ECH retry path is a signal**: a client that omits the GREASE extension (sends no ECH to a non-ECH server) is indistinguishable from normal; but sending ECH that fails and retrying *in plaintext* can be correlated. `retry_without_ech: true` (`dpi_bypass.rs:307`) is currently unconditional.
- **Proposed architecture:** Wire `fetch_ech_config(domain)` into the wreq stealth client for domains that publish HTTPS `ech=` records, fetching the config over **encrypted DNS riding the same egress** (§H) so config-fetch itself isn't the leak. Per-network policy: if a network blocks ECH (connection fails / GREASE absent), disable ECH for that network automatically (learning, §C) to avoid the tell-tale retry. Only target Cloudflare/Firefox-compatible endpoints.
- **Integration point/file:** `src/browser/dpi_bypass.rs` `fetch_ech_config` → caller in `src/stdlib/stealth_http.rs` client builder; DoH fetch moved behind §H's DNS-over-egress client.
- **Dependencies:** rustls with ECH support (or hickory-dns ECH via the `ech` feature) — verify crate support; wreq/BoringSSL ECH support is limited, so this may land in a rustls-based path first.
- **Privacy+security effect:** Hides destination SNI from on-path observers — a genuine privacy win where it works.
- **Tradeoffs:** Not universal (server + network support); ECH-implied-Chrome only; blocked networks need the learning fallback.
- **Migration difficulty:** 🟡 Medium (crate ECH support + policy).
- **Validation:** Against a Cloudflare ECH-enabled host, assert `ech_config_list` is non-empty and the handshake completes; assert ECH is disabled on a network that blocks it.

### H. Encrypted DNS as the Egress Data-Plane

- **Existing state:** A/AAAA via **system resolver** (`network_stealth.rs:223`); DoH only for ECH config fetch (`dpi_bypass.rs:387`). `DnsPrefetchCache` (`:273`) prefetches via `tokio::net::lookup_host` (system).
- **Problem:** This is the **single biggest, deterministic leak** (see §2): destination domains are visible in plaintext DNS, and censors use this to block/poison. Encrypting DNS *without* routing it through the same obfuscated egress is pointless — a DoH query to `1.1.1.1` from the raw host reveals the query and the host's real IP.
- **Proposed architecture:** Make DNS part of the transport: resolve through **the same `CensorshipTransport`/proxy/Tor egress** as data (DoH/DoT/DoQ via hickory `TokioAsyncResolver`, or ODoH/ODoHTTPS RFC 9230 for resolver-blindness where a public ODoH target exists). Extend `DnsPrefetchCache` to store results keyed by transport so rotating transports don't reuse poisoned entries. Add split-horizon detection (query the same name via 2+ resolvers; if answers differ wildly, suspect DNS tampering and route to a different resolver).
- **Integration point/file:** `crates/tallow-net` new `dns/` module (DNS-over-egress), `src/browser/network_stealth.rs` `happy_eyeballs_connect_family` + `DnsPrefetchCache` to use it, `src/browser/dpi_bypass.rs` ECH fetch to reuse it.
- **Dependencies:** `hickory-resolver` (already in tree, `dpi_bypass.rs:11`) with DoH/DoT/ODoH features.
- **Privacy+security effect:** Closes the DNS control-plane leak; prevents observation, poisoning, and split-horizon blocking of destination names.
- **Tradeoffs:** DoH adds latency/round-trips; a public ODoH target adds third-party dependency; DNS-over-Tor can be slow. Must avoid a **DNS/dual-stack leak** — reuse `happy_eyeballs_connect_v4` guard (`network_stealth.rs:201-207`).
- **Migration difficulty:** 🟡 Medium (the resolver plumbing is the bulk; leak-guard reuse is ready).
- **Validation:** End-to-end: fetch a domain through Tor/obfs4 and assert DNS queries also traverse the egress (packet-capture on the host sees no plaintext 53). Split-horizon test with a planted poisoned resolver.

### I. Bridges / Alternate Bootstrap

- **Existing state:** No bridge support; bootstrap is only `--tor` → local SOCKS (GROUND-TRUTH §2.4). No alternate discovery/bootstrap.
- **Problem:** In hostile networks, the *first* connection (Tor bootstrap, PT bridge fetch, config) is the hardest: censors block known guard IPs and bridge-distribution endpoints.
- **Proposed architecture:** A **bridge pool** (baked-in defaults + operator-supplied + fetched over HTTPS from a bridge-authority mirror when reachable), fed to Tor via `UseBridges 1`/`Bridge <type> <line>` (see §B). For non-Tor, an **alternate bootstrap** mirror: a set of rotating config/bootstrap endpoints so the initial download is not a single blocking point. Reuse `free_proxies` and `ProxyPool` as bootstrap-time fallbacks.
- **Integration point/file:** `src/tor/manager.rs` (bridge torrc), new `src/browser/bridge_pool.rs`; wire into `main.rs` bootstrap path.
- **Dependencies:** obfs4proxy (shared with §B); optional `arti` for embed.
- **Privacy+security effect:** Provides a path in even when all public bootstrap is blocked; bridge sharing is the standard (if pressured) model.
- **Tradeoffs:** Bridge list is a point of censorship pressure; baked-in bridges burn over time (need rotation/distribution).
- **Migration difficulty:** 🟡 Medium.
- **Validation:** Spawn Tor with `UseBridges` + a test obfs4 bridge; assert bootstrap succeeds and a circuit completes.

### J. Packet-Shape Resistance (IAT, padding, MTU)

- **Existing state:** `TlsFragmenter` (`network_stealth.rs:321`), DPI `PacketAction` incl. `Delay`, `InsertGarbage`, `TlsRecordFragment` (`dpi_bypass.rs:36-65`), `TcpProfile` TTL/window (`:9`).
- **Problem:** Packet-shape (inter-arrival-time, padding distribution, segment sizes, MTU) is **statistical** — obfs4's IAT shaping is the gold standard and is *detectable at scale*; ad-hoc `InsertGarbage`/`Delay` is trivially distinguishable from real traffic and can corrupt the stream. Also, delaying/fragmenting real TLS handshakes breaks the JA4 coherence (§F).
- **Proposed architecture:** **Default off.** Only enable statistically-shaped transport via a *real* protocol (obfs4's built-in padding/IAT — prefer reusing its implementation over hand-rolled `InsertGarbage`). For ordinary HTTP, do **not** inject garbage/delay into TLS. Keep `TlsFragmenter` solely for the per-target, DPI-confirmed case (§D/F). Ensure MTU/fragmentation respects TCP_NODELAY properly (already done, `network_stealth.rs:375`).
- **Integration point/file:** gate `execute_strategy`'s `InsertGarbage`/`Delay`/`TlsRecordFragment` behind explicit config; route shape-control through the PT layer (§A/B) rather than the HTTP client.
- **Dependencies:** obfs4's shaping (shared).
- **Privacy+security effect:** Avoids self-inflicted fingerprint incoherence; only real shaping protocols add genuine resistance.
- **Tradeoffs:** Shaping slows throughput and is still statistically detectable; hand-rolled shaping is worse than none.
- **Migration difficulty:** 🟢 Low (mostly gating).
- **Validation:** Assert default path emits a coherent, unfragmented hello; assert shaping only under the explicit PT/obfs4 path.

### K. `fetch()` / HTTP-first Egress Unification

- **Existing state:** `fetch()` is **barebones** (`src/interp.rs:3341-3431`): throwaway agent, no proxy, no stealth, no PT. The stdlib `http.rs` path IS unified (`http.rs:425-522`). `stealth_http.rs` is proxy-aware.
- **Problem:** Every censorship hardening in §A–§J is moot if a second egress path (`fetch()`, and any future HTTP-first fast path) bypasses it — the censor just targets the unhardened path.
- **Proposed architecture:** Route **all** egress (stdlib HTTP, `fetch()`, browser proxy assignment) through the single `TransportRouter`/`CensorshipTransport` (§A). `fetch()` reuses `stealth_http::get_blocking` with the active transport, instead of a throwaway client.
- **Integration point/file:** `src/interp.rs` `fetch` (`:3341`), `src/stdlib/http.rs`, `src/browser/pool.rs` `PoolConfig` egress.
- **Dependencies:** §A router.
- **Privacy+security effect:** Eliminates the unhardened fast path — no accidental plaintext/leaky egress.
- **Tradeoffs:** Minimal; `fetch()` gains proxy/stealth overhead (correct).
- **Migration difficulty:** 🟢 Low.
- **Validation:** `fetch()` and `http.get` produce identical egress (assert via a local capture) — both ride the configured transport.

---

## 5. Prioritized Roadmap (resilience-first)

| Rank | Upgrade | Topic | Effort | Resilience |
|---|---|---|---|---|
| 1 | **Encrypted DNS riding the egress data-plane** (closes the one deterministic leak) | §H | Medium | 🟢 |
| 2 | **CensorshipTransport trait + single egress router** (unifies §A+B, fixes `fetch()`/HTTP gap) | §A/K | Medium | 🟢 |
| 3 | **Wire Tor + obfs4 bridges through existing TorPool** (real code, zero callers) | §B/I | Medium | 🟢 |
| 4 | **Protocol-agility negotiation/fallback chain with per-network learning** | §C | Medium | 🟢 |
| 5 | **Wire existing ECH fetcher into stealth client + per-network ECH policy** | §G | Medium | 🟡/🟢 |
| — | Wire `TorPool::attach_browser`/`fresh_circuit` into real egress (ground-truth P0) | §B | Low | 🟢 |
| — | Gate fragmentation/mimicry to explicit per-target use; protect JA4 coherence | §D/F/J | Low | 🟢 |
| — | Domain fronting | §E | **Do not build** | 🔴 |

**Explicitly de-prioritized (fragile):** domain fronting (dead), hand-rolled packet-shape garbage injection, unconditional WebSocket/gRPC cover mimicry, fragmentation as a default.

---

## 6. Top 5 Censorship-Resistance Upgrades

1. **Plug encrypted DNS into the egress data-plane** (DoH/DoT/ODoH through the same transport; split-horizon detection). Closes the single deterministic way Tallow's destinations are observed/blocked today.
2. **Introduce a `CensorshipTransport` trait + `TransportRouter`** as the single egress choke point, and route stdlib HTTP **and** barebones `fetch()` through it — making obfs4/SS/trojan/Tor/bridges pluggable and eliminating the unhardened fast path.
3. **Wire the existing, real `TorPool`/`TorManager` into actual egress with obfs4 bridges** (`UseBridges`, PT-manager subprocess) — the largest block of already-written, real censorship code currently sitting with zero callers.
4. **Protocol-agility negotiation** — extend `negotiation.rs` to a fallback+learning chain (Direct→proxy-tiers→Tor→obfs4-bridge), demoting blocked transports per network.
5. **Wire the already-built ECH fetcher (`dpi_bypass.rs`) into the stealth client** with per-network disable-on-block policy (RFC 9250-aware), fetching ECH configs only over the encrypted DNS of upgrade #1.

---

## 7. Sources

- Tor Pluggable Transport Specification v1 — `spec.torproject.org/pt-spec/` (managed subprocess protocol for obfs4/meek).
- obfs4 (Yawning) / ScrambleSuit — unguessable padding + IAT shaping, bridge-line keyed; `obfs4-rs` crate is WIP/not production-ready (docs.rs).
- ECH — RFC 9250; Cloudflare "Encrypted Client Hello, the last puzzle piece to privacy"; Firefox enabled-by-default since 119; censors blocking ECH observed from 2024 (havenmessenger/Cloudflare).
- Domain fronting — 2018 AWS CloudFront + Google blocking after Signal in Egypt/Iran; MITRE ATT&CK T1090.004 (SNI≠Host detection); SNI/Host enforcement makes it largely dead.
- Shadowsocks / V2Ray (VLESS+Reality) / trojan — protocol-comparison and anti-detection literature (Rust ports: `shadowsocks-rust` mature; `v2ray-rust`; `obfs4-rs` WIP).
- Tallow internal — GROUND-TRUTH.md; `src/browser/{dpi_bypass,network_stealth,proxy,pool,stealth}.rs`; `src/stdlib/{tls_profile,stealth_http,http}.rs`; `src/tor/pool.rs`; `src/interp.rs` (`fetch`, `:3341`); `crates/tallow-net/src/transport/*`.
