# Tallow — Next-Generation Network Architecture: Research Report

**Agent:** agent02 (network architecture)
**Date:** 2026-08-15
**Scope:** Modern networking that could strengthen Tallow **without compromising privacy** — QUIC/HTTP3, MASQUE, WebTransport, WireGuard/Noise, multiplexed transports, multipath, connection migration, P2P overlays, DHTs, rendezvous, NAT traversal (ICE/STUN/TURN), relay fallback, congestion control (BBR), traffic scheduling, connection pooling, transport abstraction, network path diversity.
**Method:** Read-only source audit of `/mnt/Personal/Nixe` (every claim cites `file:line`) + external primary sources (RFC 9000-series, RFC 9114, RFC 9297/9298/9484, RFC 8445/8489/8656, RFC 8684, IETF drafts for WebTransport/BBR/MPQUIC, WireGuard/Noise spec). Defensive: only capabilities verified in source are stated as "REAL"; everything else is flagged.
**Classification legend:** REAL = verified implementation in source · STUB = placeholder/honest "not built" · SIM = simulation (returns shaped values, no real network) · GATED = feature-gated/not wired to runtime.

---

## 1. Executive Summary

Tallow's networking is **far more mature than the "stubbed" shorthand implies** — but it is *imbalanced*. The **data plane is real and strong**: a genuine QUIC transport on `quinn 0.11` (`crates/tallow-net/src/transport/quic.rs`), a QUIC→TCP+TLS `FallbackTransport` (`transport/fallback.rs`), a unified `Transport`/`PeerChannel` abstraction (`transport/mod.rs`), a real QUIC/STUN hole-punch P2P negotiator with symmetric-NAT detection and relay fallback (`transport/p2p.rs`, `nat/*`), real mDNS LAN discovery (`browser/distributed/discovery.rs`, `mdns-sd`), a proxy/Tor pool with real SOCKS5 health checks and circuit rotation (`browser/proxy.rs`, `src/tor/*`), and real `snow`-based Noise crypto (`stdlib/crypto.rs:3590-3722`). HTTP/3 exists as a real stdlib path (`stdlib/net.rs` `quic_h3_request*`, `h3` + `h3-quinn`).

But the **control plane and the egress/anti-censorship seams are weak**:
- The distributed pool's control transport — `CdpRelay::start()` (`src/browser/distributed/relay.rs:28-35`) — is the one explicit **STUB**: it only flips a bool and never opens a QUIC listener, despite the comment pointing at `quinn::Endpoint::server()`.
- The **relay directory is empty** (`crates/tallow-net/src/relay/directory.rs:48-57` — "no directory service configured") so there is no WAN rendezvous beyond a hardcoded `relay.tallow-lang.org:6880` in `stdlib/transfer_net.rs:259`.
- The WireGuard/Tunnel path is **SIM** unless the `wireguard` cargo feature compiles the real `snow` tunnel (`stdlib/net.rs:1289-1382`).
- The **DHT is real but rudimentary** (UDP broadcast to a static peer list, in-memory store — no Kademlia routing/buckets, `stdlib/transfer.rs:979-1060`); the **swarm/peer overlay is pure simulation** (`transfer.rs:946-977`).
- **No transport fingerprint for QUIC/HTTP3** (TLS JA3/JA4 are impersonated; the QUIC Initial + transport-params fingerprint is not), **no connection migration**, **no multipath**, **no MASQUE**, **no TURN allocation**, **no BBR** enabled.

The highest-leverage, privacy-preserving upgrades are therefore **not** "adopt new standards wholesale" — Tallow already has most transport primitives. They are (a) **finish the control-plane QUIC listener + a WAN relay directory**, (b) **add MASQUE (HTTP/3-over-443) as the outer transport for the relay/proxy** to defeat UDP throttling and blend with normal HTTPS, (c) **enable QUIC connection migration** for mobile network-switch resilience, (d) **impersonate the QUIC transport fingerprint** in the unified stealth HTTP client and route h3 through the proxy, and (e) **wire the real `snow` Noise tunnel** into the control channel.

Things to **deliberately NOT adopt** for privacy: concurrent multipath (merges identities across interfaces), public Kademlia DHT for rendezvous (leaks node IPs + query metadata), plaintext TURN (third party sees traffic), and any large-buffer/BLAST congestion setting that widens a traffic-timing signature during identity mixing.

---

## 2. Tallow Networking Baseline (verified)

| Component | Verdict | Evidence |
|---|---|---|
| QUIC transport (`QuicTransport`) | **REAL** | `crates/tallow-net/src/transport/quic.rs` (bind/accept/connect/send/recv, length-prefixed framing) |
| Transport abstraction | **REAL** | `Transport` trait + `FallbackTransport` (QUIC→TCP+TLS) + `PeerChannel` — `transport/mod.rs`, `transport/fallback.rs` |
| QUIC relay client + directory + resolve | **REAL** (client), **EMPTY** (directory) | `relay/client.rs` (proxy-aware, Tor DNS-leak-safe), `relay/resolve.rs`, `relay/directory.rs:48-57` |
| Relay fallback | **REAL** | `transport/connection.rs` (direct-LAN→relay), `transport/fallback.rs` |
| STUN / hole-punch / candidates / NAT detect | **REAL** | `nat/stun.rs`, `nat/hole_punch.rs`, `nat/candidates.rs`, `nat/detection.rs`, `nat/upnp.rs` |
| QUIC P2P negotiate (sym-NAT guard, relay fallback) | **REAL** | `transport/p2p.rs:97-229` (`negotiate_p2p`) |
| TURN | **Partially present** | `nat/turn.rs` exists — verify allocation path before relying |
| mDNS LAN discovery | **REAL** | `browser/distributed/discovery.rs`, `tallow-net/discovery/mdns.rs`, `mdns-sd` |
| Distributed scheduler/coordinator/registry | **REAL (in-memory)** | `browser/distributed/{coordinator,scheduler,registry}.rs` |
| **CDP relay QUIC listener** | **STUB** | `src/browser/distributed/relay.rs:28-35` |
| HTTP/3 stdlib | **REAL** | `stdlib/net.rs` `quic_connect`/`quic_h3_request*`; deps `quinn 0.11.9`, `h3 0.0.8`, `h3-quinn 0.0.10` |
| Socks5Connector | **REAL** | `crates/tallow-net/src/privacy/socks5.rs` |
| ProxyPool / tiers / health / escalation | **REAL** | `browser/proxy.rs`, `proxy_intelligence.rs`, `circuit_breaker.rs` |
| Tor manager / pool / control port | **REAL (partially wired)** | `src/tor/*`, `tallow-net/privacy/tor_control.rs` |
| Noise protocol | **REAL** | `stdlib/crypto.rs:3590-3722` (`snow`) |
| WireGuard/Tunnel | **SIM** (net.rs) / **GATED** (real via `snow`) | `stdlib/net.rs:1289-1382`; `Cargo.toml` `wireguard` feature |
| DHT | **REAL-but-rudimentary** | `stdlib/transfer.rs:979-1060` (UDP broadcast to static peers, in-memory store) |
| P2P overlay / swarm | **SIM** | `stdlib/transfer.rs:946-977` (in-memory Peer/Swarm structs) |
| Path diversity / `paths_discover` | **SIM** | `stdlib/transfer.rs:931-938` (hardcoded paths) |
| TLS fingerprint (JA3/JA4) | **REAL** | `stdlib/net.rs:79-129`, stealth modules |
| Unified proxy+TLS-fingerprint HTTP client | **REAL (post-audit fix)** | `stdlib/http.rs:60-78` `detect_proxy_url()`, wreq path honors proxy (lines ~417-521) |
| BBR / congestion control tuning | **Not enabled** | quinn-proto 0.11.13 has variants; not configured in source |
| Connection migration | **Not enabled** | quinn supports it; no explicit migration config found |
| MASQUE / WebTransport / MPQUIC / MPTCP | **Absent** | no crates/impls found |

**Key seam (from GROUND-TRUTH, `docs/mega/tallow-1000x-upgrade-2026/GROUND-TRUTH.md:60-67`):** the HTTP layer has two clients — ureq v3 (SOCKS5 proxy, no TLS fingerprint) and wreq v5 (BoringSSL TLS fingerprint, no proxy). `http.rs` has since added `detect_proxy_url()` and made the wreq path proxy-aware — **the seam is partially closed already**. The next step is giving that unified client an HTTP/3 transport that *also* honors the proxy and *also* impersonates the QUIC fingerprint.

---

## 3. Technology-by-Technology Analysis

For each: **What it is · Privacy impact · Tallow integration point · Existing state · Dependency cost · Performance · Migration difficulty · Compatibility risk · Validation.**

### 3.1 QUIC / HTTP/3 (RFC 9000-series, RFC 9114)

- **What:** UDP-based, TLS-1.3-integrated, connection-oriented transport with multiplexed streams, 0-RTT resume, and header-encrypted HTTP/3. **RFC 9000** (core), **RFC 9001** (TLS), **RFC 9002** (loss recovery/congestion), **RFC 8999** (version-independent), **RFC 9114** (HTTP/3).
- **Privacy impact:** Positive *latency* (1-RTT vs TCP+TLS's 2-3; 0-RTT resume) and *throughput* (stream multiplexing, no head-of-line blocking) — both matter for scraping through proxies. Negative *censorship/fingerprint*: QUIC is a distinctive UDP flow (fixed version field, SCID/DCID, recognizable packet layout); GFW and some enterprise firewalls throttle or drop QUIC, so QUIC is *more* visible than TCP/443.
- **Integration:** Already the base of the transfer data-plane. Next: (a) make it an optional transport of the unified HTTP client (`http.rs`), (b) use it for the CDP control channel.
- **Existing state:** **REAL** (`stdlib/net.rs`, `tallow-net/transport/quic.rs`).
- **Dependency cost:** None new — quinn 0.11.9 / h3 0.0.8 / h3-quinn already in tree.
- **Performance:** Best-in-class for many small requests (HTTP-first execution) and for high-BDP mobile links.
- **Migration difficulty:** Low for reuse; medium to expose as the stealth HTTP path.
- **Compatibility risk:** Low (standards track, widely deployed). Caveat: `h3 0.0.8` is a pre-1.0 crate — pin carefully.
- **Validation:** `crates/tallow-net/tests/direct_transfer.rs`; add an h3 e2e test through a proxy.

### 3.2 QUIC connection migration / NAT rebinding (RFC 9000 §9)

- **What:** A QUIC connection survives a change of the peer's IP/port (WiFi↔LTE handoff, NAT rebinding) by validating the new path before shifting traffic.
- **Privacy impact:** Positive *resilience*: a Tor/relay/proxy session keeps its cryptographic state across network switches instead of re-handshaking (which leaks activity and costs latency). Negative *correlation*: a shared connection ID across paths can link old and new IPs — mitigable per RFC 9000 §9.5 (use a new CID per path, disable CID reuse on migration).
- **Integration:** `QuicTransport`/`quinn::Connection`. Verify quinn 0.11's server-side migration acceptance; enable and default the per-path-CID privacy behavior.
- **Existing state:** Not configured in source.
- **Dependency cost:** None (quinn feature/behavior).
- **Performance:** Eliminates re-handshake latency on handoff; large win on mobile.
- **Migration difficulty:** Low.
- **Compatibility risk:** Low (part of RFC 9000).
- **Validation:** Unit test: connect, change local socket, assert connection survives + CID rotated.

### 3.3 MASQUE — CONNECT-UDP (RFC 9298), CONNECT-TCP (RFC 9297), CONNECT-IP (RFC 9484)

- **What:** Extended-CONNECT methods that proxy UDP/TCP/IP through an HTTP/3 session. A client opens one HTTP/3 connection to a proxy and gets a tunnel to any target. **RFC 9298** (CONNECT-UDP), **RFC 9297** (CONNECT-TCP), **RFC 9484** (CONNECT-IP).
- **Privacy impact:** **This is the single most valuable anti-censorship / traffic-blending upgrade for Tallow.** A MASQUE proxy carries arbitrary relay + scrape traffic inside ordinary HTTPS-over-443 HTTP/3 — it (a) defeats UDP/QUIC throttling/dropping by riding 443, (b) gives the relay (`RelayClient`) and the distributed pool a *plausible-looking* outer transport instead of raw QUIC, and (c) provides a TLS-encrypted, authenticated proxy tier that is indistinct from normal web traffic at the network edge. Censorship surface drops because the outer conn looks like a normal HTTPS fetch.
- **Integration:** New `ProxyTier::Masque` in `ProxyPool` (`browser/proxy.rs`); reuse `RelayClient`'s transport dispatch (`relay/client.rs:15-21`); implement CONNECT-UDP/CONNECT-TCP client on top of the existing `h3` + `h3-quinn` (quinn already in tree).
- **Existing state:** Absent.
- **Dependency cost:** Moderate. Reuse quinn + h3; implement the extended-CONNECT framing (or vendor a small MASQUE client). No heavyweight new crate required.
- **Performance:** QUIC multiplexing + 443 egress ≈ neutral-to-better than SOCKS-over-TCP for many concurrent streams; avoids proxy per-connection TCP cost.
- **Migration difficulty:** Medium (new protocol, new proxy tier, TLS cert handling on the proxy side).
- **Compatibility risk:** Low–medium: RFC 9298/9297 are standards-track and deployed (masque-go, browsers behind it); requires an HTTP/3 proxy endpoint (self-hostable).
- **Validation:** masque-go interop or a self-hosted MASQUE proxy test harness against `httpbin` through the proxy tier.

### 3.4 WebTransport (draft-ietf-webtrans-http3)

- **What:** HTTP/3 binding providing unidirectional/bidirectional streams + datagrams multiplexed over one connection; W3C WebTransport API in Chromium/Firefox.
- **Privacy impact:** Neutral-positive: lets a browser-backed control path (CDP relay) speak a single 443-flavored, multiplexed channel.
- **Integration:** The distributed pool's control channel (`distributed/relay.rs`) and the browser↔pool link.
- **Existing state:** Absent.
- **Dependency cost:** Medium (new draft stack, or use Chromium's native WebTransport via CDP).
- **Performance:** Good multiplexing for many small CDP commands.
- **Migration difficulty:** Medium.
- **Compatibility risk:** **Higher** — still an IETF *draft* (not RFC), API churn; interop across browsers/rust clients is uneven.
- **Validation:** Only worth it once draft stabilizes or for the Chromium-native path. **Recommend: defer; MASQUE covers the same control-plane need more portably.**

### 3.5 WireGuard / Noise Protocol Framework

- **What:** WireGuard's handshake is the `Noise_IKpsk2_25519_ChaChaPoly_BLAKE2s` pattern (fast, 1-RTT, forward-secret, tiny code); data plane is ChaCha20-Poly1305. The **Noise Protocol Framework** generalizes this for arbitrary psk/identity patterns.
- **Privacy impact:** Positive *latency/code-size* for authenticated tunnel setup; but a raw WireGuard UDP tunnel is itself fingerprintable (fixed IP+UDP+small-header pattern). For privacy, a Noise tunnel should be **wrapped** inside MASQUE/HTTP/3 or TCP-TLS rather than exposed as bare UDP.
- **Integration:** Tallow already has `snow` + X25519 + ChaCha20-Poly1305 (the exact WireGuard primitive set, per `crypto-vault-security.md`). Wire the *real* Noise tunnel (`Cargo.toml` `wireguard` feature) for the **distributed pool control channel** (authenticate+encrypt `CdpRelay`/coordinator signaling) and as an optional P2P overlay link.
- **Existing state:** **GATED** — `snow` is real (`crypto.rs`), but `net.rs` Tunnel methods are **SIM** (`net.rs:1328-1383` "simulated without `wireguard` feature") and the feature is off by default.
- **Dependency cost:** Low (snow already required by crypto.rs).
- **Performance:** 1-RTT setup, negligible per-packet cost.
- **Migration difficulty:** Low (crypto primitives present); medium to wire into the control channel end-to-end.
- **Compatibility risk:** Low (standards are stable; snow is a maintained port).
- **Validation:** Existing `crypto_noise_handshake/encrypt` round-trip tests; add an authenticated tunnel e2e between two pool nodes.

### 3.6 Multiplexed transports / connection pooling

- **What:** Reusing one transport/connection for many concurrent logical streams instead of per-request connections.
- **Privacy impact:** Positive *latency* and *traffic-blending*: fewer connection setups, less identifiable per-request churn. Note that pooling across *different identities* is dangerous — the pool must be keyed per identity (per proxy/Tor circuit) or it creates correlation.
- **Integration:** Tallow already has the `Transport`/`PeerChannel` abstraction and QUIC multiplexing. Add a `TransportPool` that multiplexes h3/TCP-TLS streams per identity, and a per-identity connection pool in the unified HTTP client.
- **Existing state:** Abstraction **REAL**; actual multiplexed pooling **absent** (ureq/wreq create fresh agents; SOCKS5 = new TCP per tunnel).
- **Dependency cost:** Low.
- **Performance:** Higher concurrency per node, lower setup overhead.
- **Migration difficulty:** Low–medium.
- **Compatibility risk:** Low.
- **Validation:** Load test of N concurrent scrapes over one pooled h3 conn.

### 3.7 Multipath networking (MPTCP RFC 8684 / MPQUIC draft-ietf-quic-multipath)

- **What:** Concurrently use multiple paths (WiFi+LTE) for throughput/redundancy.
- **Privacy impact:** **Negative unless disabled**: joining two interfaces into one flow correlates identities across them. Must be off by default; only acceptable on an explicit operator opt-in where both paths share one identity.
- **Integration:** Not supported by quinn 0.11 (migration ≠ multipath). Would need MPQUIC support or MPTCP at the OS.
- **Existing state:** Absent.
- **Dependency cost:** High; MPQUIC is still a draft, Rust support immature.
- **Performance:** Throughput/redundancy win on dual-homed hosts.
- **Migration difficulty:** High.
- **Compatibility risk:** **High** (draft; peer support required).
- **Validation:** N/A. **Recommend: DEFER; rely on connection migration (§3.2) for handoff resilience instead.**

### 3.8 P2P overlays / DHTs / rendezvous

- **What:** Decentralized peer discovery/routing (Kademlia DHT, gossip overlays) and centralized rendezvous (relay directory, room codes).
- **Privacy impact:** Central rendezvous (Tallow's own relay directory) is the **privacy-preserving** option: the operator controls who learns of node addresses, no metadata broadcast. Public Kademlia DHT is **privacy-negative**: node IPs and `ANNOUNCE`/`LOOKUP` queries are visible to peers, linking an identity to the content it announces/retrieves.
- **Integration:** Keep mDNS (already real, LAN-only) for LAN; **do not** hook a public DHT for rendezvous. Instead complete `relay/directory.rs` with a real (self-hosted, proxy-reachable) directory service and route it through the existing `resolve_relay_proxy` DNS-leak-safe path (`relay/resolve.rs`).
- **Existing state:** DHT **REAL-but-rudimentary** (`transfer.rs:979-1060`, UDP broadcast to static `DHT_PEERS`, no k-buckets); swarm/peer overlay **SIM** (`transfer.rs:946-977`).
- **Dependency cost:** Low to finish the directory; moderate to build a *private* Kademlia (not recommended now).
- **Performance:** Directory-based rendezvous is lower-latency and more reliable than DHT.
- **Migration difficulty:** Low.
- **Compatibility risk:** Low.
- **Validation:** Directory endpoint under a load test; assert no node IPs leak to third parties.

### 3.9 NAT traversal (ICE/STUN/TURN — RFC 8445/8489/8656)

- **What:** STUN discovers a reflexive public address; hole-punching opens NAT pinholes; TURN relays when both peers are behind symmetric NAT.
- **Privacy impact:** STUN/ICE **leak your reflexive public IP** to the STUN server; TURN **routes your traffic through a third-party relay** (they can see volume/timing, and with plaintext even content). Privacy rule: run STUN/TURN **over a proxy or Tor**, and only use TURN-over-TLS.
- **Integration:** Tallow already has real STUN/hole-punch/candidates/NAT-detect and a full `negotiate_p2p` with symmetric-NAT→relay fallback (`transport/p2p.rs`). Formalize this into proper ICE (RFC 8445) candidate prioritization + connectivity checks, and wire `nat/turn.rs` as the TURN allocation fallback, gated behind proxy-only usage.
- **Existing state:** **REAL** (STUN, hole-punch, candidates, detection, UPnP); **verify `nat/turn.rs`** allocation completeness.
- **Dependency cost:** Low–medium (mostly completing what exists).
- **Performance:** Direct P2P where possible (removes relay hop = lower latency, higher throughput); relay fallback preserves connectivity.
- **Migration difficulty:** Medium.
- **Compatibility risk:** Low (mature RFCs).
- **Validation:** Cross-NAT integration tests; assert TURN is never used in plaintext.

### 3.10 Relay fallback

- **What:** Automatic fallback from direct/P2P to a relay when NAT/discovery fails.
- **Privacy impact:** Positive *resilience*; the relay should be proxy-reachable (already the case in `relay/client.rs` via `ProxiedTcpTlsTransport` + Tor hostname resolution).
- **Integration:** **Implement the real QUIC listener in `CdpRelay::start()`** (`distributed/relay.rs:28-35`) using `quinn::Endpoint::server()` (exactly as the comment prescribes) + `rcgen` certs (comment says this is ready). This is the highest-ROI single fix — it activates the distributed pool's control plane.
- **Existing state:** `distributed/relay.rs` **STUB**; data-plane relay **REAL**.
- **Dependency cost:** Low (reuse `QuicTransport::bind`, rcgen, rustls — all present).
- **Performance:** Enables multi-node pool scaling; removes the "control plane doesn't exist" blocker.
- **Migration difficulty:** Low.
- **Compatibility risk:** Low.
- **Validation:** `distributed/relay.rs` has unit tests for the stub; extend to a real accept/route loop against `BrowserPool`.

### 3.11 Congestion control (BBR — draft-ietf-ccwg-bbr)

- **What:** Model-based CC using measured delivery rate + RTT (not loss) — sustains throughput on lossy/high-BDP links and recovers fast on mobile.
- **Privacy impact:** Neutral, *with a caveat*: aggressive CC changes traffic *timing*; during identity mixing (many distinct sources behind one exit) a very distinctive pacing could be a weak timing fingerprint — keep it conservative or exit-side.
- **Integration:** Enable BBR in quinn's congestion-controller selection for the data plane / relay transfers (quinn-proto 0.11 exposes CC variants; BBR is typically a feature flag).
- **Existing state:** Not enabled.
- **Dependency cost:** Very low.
- **Performance:** Clear win for large file/dir transfers through proxies and on mobile.
- **Migration difficulty:** Low.
- **Compatibility risk:** Low (deployed widely; still a draft but stabilized in practice).
- **Validation:** A/B throughput on a lossy mobile link; monitor for timing-signature regressions.

### 3.12 Traffic scheduling / shaping

- **What:** Pacing, per-stream prioritization, and bandwidth limits to control flow and look like expected traffic.
- **Privacy impact:** Positive *anti-fingerprinting* when shaping makes Tallow's traffic statistically similar to a real browser/user; and *resource control* (don't blow a proxy's fair-use).
- **Integration:** Tallow has `traffic_shape_create` (`net.rs`) and `bandwidth_limit/throttle` (`transfer.rs`) — verify whether real (pacing) or SIM; wire real pacing into the transport layer and add QUIC stream prioritization if quinn exposes it.
- **Existing state:** Likely SIM / lightweight — verify.
- **Dependency cost:** Low.
- **Performance:** Slightly reduces raw throughput; improves predictiveness and fairness.
- **Migration difficulty:** Low.
- **Compatibility risk:** Low.
- **Validation:** Traffic-shape unit tests; compare packet-timing distribution to a real browser baseline.

### 3.13 Transport fingerprinting & censorship resistance

- **What:** Making the transport handshake/headers indistinguishable from a real browser and resistant to DPI/SNI-based blocking.
- **Privacy impact:** **Central to Tallow's mission.** TLS fingerprinting is already handled (JA3/JA4, wreq/BoringSSL). The **two holes**: (a) **QUIC/HTTP3 transport fingerprint** — the QUIC Initial packet's version, transport params, and cipher suite order identify the stack (quinn's default is distinctive and *not* browser-like); (b) **ECH** (Encrypted ClientHello) to hide SNI (stealth module references ECH — verify end-to-end).
- **Integration:** Give the unified stealth HTTP client an h3 path that (i) impersonates a browser's QUIC transport params, and (ii) honors `TALLOW_PROXY`/`TALLOW_TOR` (the GROUND-TRUTH Phase-B seam). For censorship, add obfs4/meek/snowflake as Tor bridges (net.rs `transport_obfs4/meek/snowflake` exist — verify if real or scaffolding) and/or route egress over MASQUE §3.3.
- **Existing state:** TLS fingerprint **REAL**; QUIC fingerprint **absent**; ECH referenced but **verify**; obfs/meek/snowflake **verify**.
- **Dependency cost:** Medium (a browser-grade QUIC stack or careful transport-param impersonation; obfs4 via a maintained crate).
- **Performance:** Neutral.
- **Migration difficulty:** Medium.
- **Compatibility risk:** Medium (fingerprint must track real browsers).
- **Validation:** Compare the impersonated QUIC ClientHello against a live Chrome capture; DPI-bypass test on a real blocked network.

### 3.14 Intermittent connectivity / mobile switching

- **What:** Surviving network drop/reacquire without losing state (session resume, connection migration, reconnect, retry).
- **Privacy impact:** Positive *resilience* (no re-handshake churn that reveals activity); avoid correlating across identity boundaries.
- **Integration:** Tallow has `reconnect.rs` (real) and the scheduler; add **connection migration (§3.2)** + QUIC session resume (0-RTT) for handoff, keyed per identity.
- **Existing state:** reconnect **REAL**; migration **absent**.
- **Dependency cost:** Low.
- **Performance:** Big resilience win on mobile.
- **Migration difficulty:** Low.
- **Compatibility risk:** Low.
- **Validation:** Simulate WiFi→LTE in a test harness; assert in-flight scrape resumes.

### 3.15 Network path diversity / `paths_discover`

- **What:** Enumerating and choosing among multiple network paths/interfaces for a transfer.
- **Privacy impact:** Only privacy-preserving if path choice is tied to a *single* identity and never merges interfaces (see multipath). Useful as a *selection* (pick best single path) not a *combiner*.
- **Integration:** `stdlib/transfer.rs:931-938` `paths_discover` is **SIM** (hardcoded paths). Replace with a real interface enumeration that feeds single-path selection + the RelayDirectory latency probe (`relay/directory.rs:63-100`, real).
- **Existing state:** **SIM**.
- **Dependency cost:** Low.
- **Performance:** Better path choice = lower latency.
- **Migration difficulty:** Low.
- **Compatibility risk:** Low.
- **Validation:** Enumeration matches `ip addr` on Linux/macOS/Win.

---

## 4. Cross-Cutting Concern Matrix

| Concern | Current state | Priority fix | Privacy note |
|---|---|---|---|
| **Latency** | QUIC 1-RTT/0-RTT real; HTTP path still ureq/wreq (TCP) | h3 path in unified client; migration | 0-RTT resume keeps proxy sessions warm |
| **Throughput** | QUIC real; no BBR; SOCKS per-conn | BBR + pooled h3 | Watch CC timing signature |
| **Resilience** | Reconnect real; no migration; CdpRelay stub | migration + real CdpRelay listener | Keep per-identity pools |
| **Fingerprinting** | TLS real; QUIC absent; ECH unverified | QUIC transport-param impersonation | Must match a real browser stack |
| **Censorship** | No MASQUE; obfs/meek/snowflake unverified | MASQUE over 443; verify obfs | Outer conn looks like HTTPS |
| **Connection setup** | QUIC real; proxy per-conn TCP | pooled multiplexing; 0-RTT | Fewer setup bursts = less ident |
| **Mobile switching** | reconnect real; no migration | connection migration (§3.2) | New CID per path |
| **Intermittent conn** | reconnect + retry real | + session resume | Keep identity on resume |

---

## 5. Top 5 Network Upgrades for Tallow (ranked by privacy-preserving value / cost)

1. **Real QUIC listener in `CdpRelay` + a WAN relay directory** — lowest cost, unlocks the whole distributed browser-pool control plane over authenticated/encrypted QUIC; replaces the one explicit STUB (`distributed/relay.rs:28-35`) and the empty `relay/directory.rs`. *Cost: low. Privacy value: high (control traffic encrypted, no plaintext CDP).*
2. **MASQUE (CONNECT-UDP/CONNECT-TCP over HTTP/3) as relay/proxy outer transport** — the biggest censorship-resistance + traffic-blending win; rides 443, defeats UDP throttling, gives `RelayClient`/pool a plausible outer layer. *Cost: medium. Privacy value: very high.*
3. **QUIC connection migration + session resume** — keeps Tor/relay/proxy sessions alive across WiFi↔LTE with a rotated per-path CID; directly fixes mobile switching + intermittent connectivity. *Cost: very low. Privacy value: high (less re-handshake churn, no cross-path correlation).*
4. **QUIC/HTTP3 transport-fingerprint impersonation + proxy-aware h3 in the unified stealth client** — closes the "we impersonate TLS but not QUIC" hole and completes the GROUND-TRUTH proxy+TLS-fingerprint seam with an h3 path that honors `TALLOW_PROXY`/`TALLOW_TOR`. *Cost: medium. Privacy value: high.*
5. **Wire the real `snow` Noise tunnel for the pool control channel** — replaces the SIM WireGuard path with the already-present Noise handshake for authenticated, forward-secret, low-latency inter-node signaling (wrapped in HTTP/3/MASQUE to avoid the bare-UDP fingerprint). *Cost: medium. Privacy value: high.*

Honorable mentions: enable BBR (very low cost), formalize ICE + proxy-only TURN fallback (medium), real `paths_discover` (low).

---

## 6. Privacy Guardrails — What NOT to adopt

- **Concurrent multipath (MPTCP/MPQUIC)** — merges identities across interfaces; correlations that break anonymity. Off by default; defer.
- **Public Kademlia DHT for rendezvous** — leaks node IPs and announce/lookup metadata to peers. Use Tallow's own (proxy-reachable) relay directory instead.
- **Plaintext TURN / third-party TURN without proxy** — a relay that sees volume+timing (and content if unencrypted). Only TURN-over-TLS via proxy/Tor.
- **Aggressive BBR/large buffers while identity-mixing** — distinctive pacing is a timing fingerprint at a shared exit.
- **Cross-identity connection pooling** — never reuse a transport across different proxy/Tor identities.

---

## 7. Flags / Open Questions

1. **`nat/turn.rs`** — exists in `crates/tallow-net/src/nat/`; confirm the TURN allocation (RFC 8656) path is complete vs. scaffolding before relying on it as the ICE fallback.
2. **`net.rs` obfs4 / meek / snowflake** (`transport_obfs4/meek/snowflake_create`, `net.rs:1772-1826`) — verify whether these are real pluggable transports or SIM; they matter for Tor censorship resistance.
3. **ECH end-to-end** — stealth module references ECH; confirm it actually emits Encrypted ClientHello and is wired to the unified client.
4. **quinn 0.11.9 migration behavior** — confirm server-side migration acceptance and the API to force per-path CID rotation; add a unit test before relying on §3.2.
5. **`h3` 0.0.8 + `h3-quinn` 0.0.10** are pre-1.0; pin exact versions and add an interop test (the h3 stdlib path is real but thinly tested).
6. **WireGuard `snow` tunnel** — the `wireguard` cargo feature + snow are real; the net.rs `Tunnel` methods are SIM behind it. Decide whether the Noise tunnel is worth wiring for the control channel now, or defer in favor of MASQUE.
7. **`traffic_shape_create` / `bandwidth_limit`** — verify real pacing vs SIM; real shaping is required for §3.12 anti-fingerprint value.
8. **WebTransport** — defer (draft). Revisit once `draft-ietf-webtrans-http3` stabilizes or for the Chromium-native CDP path only.

---

## 8. References (primary sources)

- RFC 9000 (QUIC), RFC 9001 (QUIC TLS), RFC 9002 (QUIC loss/congestion), RFC 8999 (version-independent QUIC), RFC 9114 (HTTP/3), RFC 9000 §9 (connection migration).
- RFC 9298 (MASQUE CONNECT-UDP), RFC 9297 (MASQUE CONNECT-TCP), RFC 9484 (CONNECT-IP).
- draft-ietf-webtrans-http3 (WebTransport over HTTP/3) — draft, not yet RFC.
- draft-ietf-ccwg-bbr / draft-cardwell-iccrg-bbr (BBR congestion control) — draft, stabilized in practice.
- RFC 8445 (ICE), RFC 8489 (STUN), RFC 8656 (TURN).
- RFC 8684 (MPTCP), draft-ietf-quic-multipath (MPQUIC) — draft.
- WireGuard / Noise Protocol Framework — `Noise_IKpsk2_25519_ChaChaPoly_BLAKE2s` (handshake), ChaCha20-Poly1305 (data); Noise spec, noise protocol (noiseprotocol.org).
- Tallow ground truth: `docs/mega/tallow-1000x-upgrade-2026/GROUND-TRUTH.md`, `proxy-tor-networking.md`, `http-first-execution.md`, `stealth-antidetection.md`.
