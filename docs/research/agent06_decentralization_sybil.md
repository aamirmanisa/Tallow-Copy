# Tallow — Decentralization, Peer Discovery & Sybil-Resistance: Research Report

**Agent:** agent06 (decentralization / peer discovery / sybil-resistance)
**Date:** 2026-08-15
**Scope:** How Tallow discovers, trusts, selects, and communicates with peers/nodes in
`src/browser/distributed/*` and the `tallow-net` discovery/transport crates. Attack risks:
Sybil, eclipse, malicious directories, topology manipulation, node impersonation, discovery
poisoning, route/geographic/hosting concentration. Defenses: distributed discovery, multiple
sources, authenticated descriptors, trust minimization, diversity-aware path selection,
resource proofs, stake-independent anti-Sybil. **No token economics introduced** unless
technically justified (none is).
**Method:** Read-only source audit of `/mnt/Personal/Nixe` (every claim cites `file:line`) +
external primary sources (Tor consensus/guard-node path spec, I2P netDb/floodfill, Sybil &
eclipse-attack literature). Defensive: only capabilities verified in source are stated as REAL.
**Classification legend:** REAL = verified implementation · STUB = placeholder/honest "not built"
· SIM = simulation (returns shaped values) · GATED = feature-gated/not wired · UNWIRED = compiled
but no production caller.

---

## 1. Executive Summary

Tallow's distributed-browser-pool subsystem is **structurally real but functionally inert and
security-anonymous**. Every file in `src/browser/distributed/` is genuine Rust with passing unit
tests, but the module is **UNWIRED**: `pub mod distributed;` (`src/browser/mod.rs:29`) is the only
reference from outside the folder; **no production caller** constructs `PoolDiscovery`,
`NodeCoordinator`, `WorkDistributor`, `CdpRelay`, or `SessionRegistry` (verified by repo-wide
search — the only matches are within `distributed/` itself and its own tests; `pool.rs` never
imports it, and `main.rs:6294` only prints "distributed mode" in help text). So today the entire
attack surface is dormant unless a future wiring lands it.

Within that dormant surface the **absence of identity is the root cause of every risk**:
- **No node identity / no cryptographic keys.** `NodeInfo.node_id` is an arbitrary `String`
  (`coordinator.rs:22`). Discovery fabricates `node_id = "manual-{i}"` (`discovery.rs:92`) or an
  mDNS fullname (`discovery.rs:140`). Nothing ties a node to a secret key. Minting identities is
  free → **Sybil is trivial**.
- **No authentication on any message.** Heartbeats are inserted into `ClusterState` with zero
  verification (`coordinator.rs:123-125`). The QUIC relay binds with a runtime-generated
  self-signed cert and **`with_no_client_auth()`** (`relay.rs:197`) → **any client** on the wire
  can send CDP commands and impersonate any node → **node impersonation, malicious-directory**.
- **Discovery is a single, unauthenticated channel.** mDNS `_tallow._tcp.local.` TXT `fp`
  fingerprint is not signed/verified (`tallow-net/discovery/mdns.rs:70-71`, `lan.rs:74`);
  mDNS has no identity → **discovery poisoning / eclipse**.
- **Selection is concentration-prone and not diversity-aware.** `ClusterState::best_node` picks
  max `idle_slots` (`coordinator.rs:75-80`); the scheduler pins each **domain to one node** via a
  non-cryptographic `DefaultHasher` ring (`scheduler.rs:68-85`) keyed by **attacker-chosen**
  `node_id` → **topology manipulation, route/geo/hosting concentration** (a single ASN, country,
  or VM host can own a whole domain's traffic with no counterweight).
- **No resource proofs, no trust anchors, no directory authority.** `relay/directory.rs:48-57`
  is empty ("no directory service configured"). The DHT is rudimentary (`stdlib/transfer.rs:979`).

The highest-leverage, lowest-risk hardening is **(a) introduce Ed25519 node identity +
signature verification** (Tallow already has REAL Ed25519 in `src/crypto.rs` and REAL Noise via
`snow` in `stdlib/crypto.rs:3590`), **(b) require mutual TLS / client-auth on the relay**, **(c)
cross-validate multiple discovery sources**, **(d) replace the attacker-chosen consistent-hash
ring with public-key-derived rendezvous hashing + diversity-aware selection**, and **(e) cap node
share per ASN//24/country and add a challenge-response (connect-back) proof**. These reuse
existing crypto and transport primitives and do **not** require tokens.

---

## 2. Tallow Peer-Layer Baseline (verified)

| Component | Verdict | Evidence |
|---|---|---|
| Distributed module compiled | **REAL, UNWIRED** | `src/browser/mod.rs:29`; no external callers |
| Discovery modes (manual/mdns/hybrid) | **REAL** | `distributed/discovery.rs:42-76` |
| mDNS LAN discovery (real multicast) | **REAL** | `tallow-net/src/discovery/mdns.rs`, `mdns-sd` daemon |
| Room-code LAN advertiser + browse | **REAL** | `tallow-net/src/discovery/lan.rs` (`LanAdvertiser`, `discover_sender`) |
| Gossip coordinator (in-memory) | **REAL (in-memory)** | `distributed/coordinator.rs` — heartbeat into HashMap, no wire |
| Session registry (in-memory, TTL) | **REAL** | `distributed/registry.rs` |
| Consistent-hash scheduler (domain-affine) | **REAL** | `distributed/scheduler.rs` — `DefaultHasher` ring |
| CDP relay (QUIC listener) | **REAL now, NO client auth** | `distributed/relay.rs:43-78` (quinn), `:197` `with_no_client_auth()` |
| QUIC/P2P/Noise transport primitives | **REAL** | `tallow-net/src/transport/{quic,p2p,negotiation}.rs`; `stdlib/crypto.rs:3590` (snow Noise) |
| Relay directory | **EMPTY** | `tallow-net/src/relay/directory.rs:48-57` |
| Signaling/rendezvous client | **REAL** | `tallow-net/src/signaling/{client,protocol}.rs` |
| DHT | **Rudimentary** | `stdlib/transfer.rs:979-1060` (UDP broadcast, static peers, in-memory) |
| Ed25519 / X25519 / ChaCha20 / ML-KEM | **REAL** | `src/crypto.rs` (GROUND-TRUTH), `src/share.rs:105` (X25519) |
| Node identity (key-bound) | **ABSENT** | `node_id` is a plain `String` everywhere |
| Authenticated discovery | **ABSENT** | `fp` TXT unsigned (`mdns.rs:70-71`) |

**Bottom line:** the transport and crypto *primitives* Tallow needs are all REAL and already
present. What is missing is the **identity + trust + diversity layer** that binds them, and the
**wiring** that activates the module.

---

## 3. Attack-Risk Analysis (Tallow-specific)

For each attack, the column `Current exposure` states precisely where Tallow is vulnerable today
(given the module is unwired, these are the exposures that open the moment it is wired, plus any
that already exist in the real mDNS/DHT paths).

### 3.1 Sybil (identity forgery at scale)
- **Mechanism:** mint unlimited identities, then dominate discovery, heartbeats, the hash ring,
  and any voting/selection that counts nodes.
- **Current exposure:** **CRITICAL.** `node_id` is free-form; nothing requires a key. `manual`
  nodes are `manual-0, manual-1, …` (`discovery.rs:92`); mDNS peers are any fullname a host
  advertises (`discovery.rs:140`). Coordinator inserts heartbeats blindly (`coordinator.rs:123`).
  An attacker who can reach discovery can appear as hundreds of distinct nodes.
- **Tor/I2P reference:** Tor resists Sybil via *identity+flags* (a relay must keep a stable
  Ed25519 identity and demonstrate uptime/bandwidth to earn the Guard flag). I2P router info is
  signed with the router's identity key (netDb).
- **Tallow gap:** no identity, no uptime gate, no capacity proof.

### 3.2 Eclipse (monopolize a victim's peer set)
- **Mechanism:** flood the peer table so every outbound choice lands on attacker-controlled
  nodes; victim sees a distorted topology and can be cut off from honest peers.
- **Current exposure:** **HIGH.** There is a **single discovery channel** (mDNS multicast) plus an
  operator config list; if a malicious node is the only one answering `_tallow._tcp.local.`, the
  whole node set is attacker-controlled. `ClusterState` has no "known-good bootstrap set," no
  per-source connection cap, no preferential treatment of pinned/out-of-band seeds. No guard-node
  persistence (Tor's defense).
- **Tallow gap:** no pinned bootstrap set, no randomization beyond "largest idle slot," no
  connect-back validation that a peer is reachable and real.

### 3.3 Malicious directory (poisoned rendezvous / relay directory)
- **Mechanism:** attacker runs the directory authority / relay list / signaling endpoint and
  returns attacker-controlled addresses.
- **Current exposure:** **HIGH in structure.** `RelayDirectory` is **empty** (`directory.rs:48-57`);
  `fetch_relays` does not contact any service. There is a hardcoded `relay.tallow-lang.org:6880`
  in `stdlib/transfer_net.rs:259` (per agent02) — a single point of trust. A compromised or
  malicious directory = total route control. `RelayInfo` has `region`/`latency` (`directory.rs:14-22`)
  but no signature by a trusted authority.
- **Tallow gap:** no multi-authority consensus, no signed descriptors, no trust anchor.

### 3.4 Topology manipulation (tune position to capture traffic)
- **Mechanism:** choose node position/keys so that specific domains (targets) hash onto the
  attacker's nodes.
- **Current exposure:** **CRITICAL by design.** The scheduler hashes the **domain** with
  `DefaultHasher` (`scheduler.rs:74-75`) onto a ring built from **node_id strings the attacker
  chooses** (`scheduler.rs:44`, `:91-100`). Because `node_id` is arbitrary, an attacker can
  brute-force a `node_id` whose ring segment covers any popular target domain, then advertise it.
  `DefaultHasher` is not a keyed PRF — it is SipHash without a secret key, so ring positions are
  fully predictable. **Domain-affine pinning** (`scheduler.rs:168-180`) makes each domain a
  single point of trust: one node owns *all* sessions/cookies/proxy for that domain.
- **Tallow gap:** keyed (HMAC) hashing; node_id must be **derived from a public key** (cannot be
  freely chosen); rendezvous hashing (highest-random-weight) instead of attacker-adjustable vnodes.

### 3.5 Node impersonation (take another node's identity)
- **Mechanism:** claim a victim's `node_id`, hijack its sessions.
- **Current exposure:** **CRITICAL.** `NodeInfo` and heartbeats are unsigned; `SessionRegistry`
  maps external→node/session with no proof of ownership (`registry.rs:58-72`); `CdpRelay`
  `route_command` trusts a caller-provided `session_id` and returns the owner
  (`relay.rs:108-113`) with **no client auth** on the QUIC connection (`relay.rs:197`). Anyone on
  the network who can reach the relay port can claim any session.
- **Tallow gap:** session ownership bound to node identity + signature; mutual TLS.

### 3.6 Discovery poisoning
- **Mechanism:** advertise fake/invalid node descriptors (false `fp`, fake capacity, spoofed
  hostname) to steer selection.
- **Current exposure:** **HIGH.** mDNS TXT `fp` fingerprint is advertised unauthenticated
  (`mdns.rs:70-71`) and only *displayed*, never verified against a key; `lan.rs` even *truncates*
  the fingerprint to 4 hex chars (`lan.rs:69-74`) purely for unlinkability — which also means it
  proves nothing. `DiscoveredNode.max_browsers` is hardcoded `4` (`discovery.rs:94,143`), so
  capacity is not even advertised truthfully, let alone proven.
- **Tallow gap:** signed descriptors; capacity/uptime proofs; challenge-response.

### 3.7 Route / geographic / hosting concentration
- **Mechanism:** all traffic funnels through nodes that share an ASN, country, or datacenter,
  enabling correlation, blocking, or a single compromised host.
- **Current exposure:** **HIGH.** `best_node` = max idle slots (`coordinator.rs:75-80`) — pure
  capacity, no diversity term. Domain pinning worsens it: a target domain's entire profile lives
  on exactly one node (`scheduler.rs`). There is **no ASN/country/hosting metadata** in
  `NodeInfo` (`coordinator.rs:21-27`) and no diversity constraint on path/selection.
- **Tallow gap:** diversity-aware selection + diversity metadata + per-ASN//24/country caps.

---

## 4. Defenses — Research and Tallow Integration

Each defense below follows the required template: **existing Tallow state → problem →
proposed architecture → integration point/file → dependencies → privacy+security effect →
tradeoffs → migration difficulty → validation.** All reuse REAL Tallow crypto/transport; none
needs token economics.

### 4.1 Authenticated node identity (Ed25519) — foundation for everything
- **Existing state:** REAL Ed25519 in `src/crypto.rs`; REAL X25519 `src/share.rs:105`; REAL
  Noise via `snow` (`stdlib/crypto.rs:3590`). No key exists on any `NodeInfo`.
- **Problem:** every other defense (authenticated descriptors, anti-impersonation, keyed hashing)
  requires that `node_id` *be* a function of a private key.
- **Proposed architecture:** Add a `NodeIdentity { public_key: [u8;32], node_id: String }` where
  `node_id = hex(ed25519_pk[..16])` (collision-bounded, stable, not choosable except by holding
  the key). Persist the key in the existing vault/db so it survives restarts (stable identity
  across sessions, mirroring Tor relay keys). Sign every `NodeInfo`, heartbeat, descriptor, and
  relay `RemoteCommand` with the node key.
- **Integration point/files:** `src/browser/distributed/coordinator.rs` (`NodeInfo` gains
  `public_key` + `signature`); new `src/browser/distributed/identity.rs`; reuse `src/crypto.rs`
  Ed25519; key storage via existing vault (`db.rs`).
- **Dependencies:** existing Ed25519; no new crate needed.
- **Privacy+security effect:** kills Sybil-by-name, node impersonation, and unkeyed topology
  manipulation in one move. Node keys are public (not secret), so privacy is unaffected.
- **Tradeoffs:** key persistence is a linkability anchor (same node = same ID across runs) —
  trade-off vs. the existing unlinkability posture in `lan.rs` (which *truncates* `fp`). Mitigate:
  per-run ephemeral identity is fine for LAN one-shot transfers, but **cluster membership requires
  stable keys**; expose both modes explicitly.
- **Migration difficulty:** LOW-MEDIUM. New struct fields + signature plumbing; unit tests exist
  to update. No schema change to the (in-memory) registry.
- **Validation:** unit tests: forged heartbeat (wrong key) rejected; stable `node_id` across
  restarts with persisted key; signature verify on every accept.

### 4.2 Authenticated / signed descriptors + capacity & uptime proof (resource proofs, stake-independent)
- **Existing state:** `DiscoveredNode.max_browsers` hardcoded `4` (`discovery.rs:94,143`);
  `NodeInfo` idle/max fields are self-reported (`coordinator.rs:24-26`); no uptime tracking.
- **Problem:** self-reported capacity invites lying to attract traffic (honeypot) or repel it
  (denial). Uptime/bandwidth are the classic non-token Sybil resources (Tor Guard flag).
- **Proposed architecture:** Descriptors carry: signed capacity claim + a **proof of liveness**
  (challenge-response connect-back: the *discoverer* opens a real connection to the advertised
  address and requires a signed nonce reply) + a **proof of capacity** (advertiser proves it can
  actually launch N browsers by a bounded cost, or reports measured concurrency). Add an
  **uptime/age requirement** (node must have been continuously reachable ≥ T before it earns a
  "trusted" flag and eligibility for domain ownership). This is stake-independent — it costs CPU
  + bandwidth + time, not tokens.
- **Integration point/files:** `discovery.rs` (validate proof before accepting a peer),
  `coordinator.rs` (`NodeInfo` gains `claimed_uptime`, `proof_nonce`, `signature`), new
  `src/browser/distributed/proof.rs` (challenge-response + connect-back client).
- **Dependencies:** existing `quinn`/`Transport` for connect-back; existing Ed25519 for nonce sig.
- **Privacy+security effect:** makes Sybil *cost real resources*, filters ephemeral nodes,
  prevents fake-capacity honeypots.
- **Tradeoffs:** connect-back adds a network round-trip to discovery (latency); uptime gating
  delays new-node utility; strictness can exclude honest-but-new peers — use graduated trust
  rather than binary.
- **Migration difficulty:** MEDIUM. New proof module + discovery-flow change; tests gated so CI
  needs no network (like existing `discover_manual_is_offline_safe`, `discovery.rs:190-196`).
- **Validation:** offline-safe unit tests for proof crypto; integration test with a real local
  loopback challenge-response; ensure `cargo test` passes without mDNS (existing pattern).

### 4.3 Multiple / cross-validated discovery sources + pinned bootstrap set (eclipse defense)
- **Existing state:** discovery has manual + mDNS + hybrid (`discovery.rs:42-76`); a real
  signaling client (`tallow-net/src/signaling/client.rs`); a real DNS-SD module
  (`tallow-net/src/discovery/dns_sd.rs`); an empty relay directory. These channels are never
  combined into one trusted view.
- **Problem:** a single channel (mDNS) is eclipse-able and poisonable; there is no
  operator-pinned bootstrap set and no cross-source agreement.
- **Proposed architecture:** A `PeerTable` aggregator that fuses **all** channels (manual config,
  mDNS, DNS-SD, signaling/rendezvous, relay directory) into one view with per-source provenance.
  Rules: (a) an **operator-pinned bootstrap set** (out-of-band addresses) is always retained and
  can never be evicted by discovery — this is Tallow's "known-good" anchor; (b) a node seen by
  **≥2 independent sources** (or by 1 source + a verified connect-back) earns "trusted"; (c)
  per-source connection caps (≤ N nodes per discovery channel) so no single channel can flood the
  table (eclipse mitigation); (d) heartbeats only refresh nodes that already passed proof.
- **Integration point/files:** new `src/browser/distributed/peertable.rs`; `discovery.rs` feeds
  it; `coordinator.rs` reads from it.
- **Dependencies:** existing mDNS, DNS-SD, signaling client, relay directory; no new deps.
- **Privacy+security effect:** eclipse-resistant (pinned seeds always reachable), poisoning-resistant
  (multi-source agreement + caps), still distributed (no single central directory required).
- **Tradeoffs:** multi-source fusion is more code and more discovery traffic; stricter caps may
  under-utilize capacity; pinned set is a static single point in the *trust model* (but out-of-band,
  so not network-attackable).
- **Migration difficulty:** MEDIUM. New module; discovery/coordinator wiring; keep the existing
  `PoolDiscovery` API as a thin wrapper for compatibility.
- **Validation:** tests for source-agreement threshold, per-source caps, pinned-seed non-eviction,
  and channel-independent discovery (each source mocked).

### 4.4 Keyed rendezvous hashing + diversity-aware selection (topology & concentration defense)
- **Existing state:** scheduler uses `DefaultHasher` on domain → ring keyed by attacker-chosen
  `node_id` (`scheduler.rs:68-100`); `best_node` picks max idle (`coordinator.rs:75-80`);
  `NodeInfo` has no ASN/country/host info (`coordinator.rs:21-27`).
- **Problem:** predictable, attacker-adjustable ring positions (topology manipulation); single-node
  domain ownership (concentration); pure-capacity selection (no diversity).
- **Proposed architecture:**
  1. **Keyed, identity-bound hashing:** node position = `HMAC(node_pubkey, secret)` or
     `H(node_pubkey)` in **rendezvous hashing** (highest-random-weight: each candidate node
     computes `H(domain || node_pubkey)`, highest wins). Because `node_id` = pubkey (from §4.1),
     the attacker **cannot choose** a ring position that captures a specific domain — they must
     brute-force an Ed25519 keypair, which is infeasible. This directly fixes §3.4.
  2. **Diversity-aware selection:** extend selection score = `idle_slots + diversity_bonus` where
     bonus rewards picking a node whose (ASN, country, hosting provider, /24) differs from the
     nodes already carrying load; add **caps** (max % of domains on one ASN / country / /24 /
     host). Populate ASN/country from the existing `proxy_intelligence`/geo data Tallow already
     ships (per GROUND-TRUTH §2.4).
  3. **Optional guard-style persistence** (Tor model): keep a small set of long-lived, proven,
     diverse "guards" for a domain's egress rather than re-selecting every request — reduces
     profiling and enables up-time-based trust.
- **Integration point/files:** `scheduler.rs` (replace `build_ring`/`assign` with rendezvous
  hashing; add diversity score); `coordinator.rs` (`NodeInfo` gains ASN/country/host fields);
  new `src/browser/distributed/diversity.rs`.
- **Dependencies:** existing `proxy_intelligence` ASN DB; existing crypto (HMAC / ed25519); no new crates.
- **Privacy+security effect:** kills topology manipulation; spreads a target domain's traffic across
  diverse nodes; reduces single-host/ASN correlation.
- **Tradeoffs:** diversity constraints reduce raw throughput (spreads load thinner);
  rendezvous hashing is O(nodes) per lookup vs. O(log n) for a ring — negligible at browser-pool
  scale; ASN/country metadata is coarse and can be spoofed (mitigate by connect-back from §4.2
  observing real source IP). **Domain-affine pinning stays** (cookies/proxy integrity) — but now
  the pinned owner is chosen by public key, not by a disposable `node_id`.
- **Migration difficulty:** MEDIUM. Scheduler rewrite is contained; existing scheduler tests
  (`scheduler.rs:156-238`) need updating to the new selection semantics.
- **Validation:** test that a brute-forced pubkey cannot preferentially capture a chosen domain;
  test diversity caps prevent ASN over-concentration; keep domain-pinning invariant test.

### 4.5 Mutual TLS / authenticated CDP relay (impersonation & malicious-directory defense)
- **Existing state:** relay binds QUIC with a runtime self-signed cert and
  **`with_no_client_auth()`** (`relay.rs:197`); it trusts any caller's `session_id`
  (`relay.rs:108-113`).
- **Problem:** unauthenticated relay = anyone on the wire can send CDP commands, read routing
  metadata, and impersonate any session owner (§3.5). The self-signed cert is generated fresh each
  start (`relay.rs:190`) so it cannot even be pinned.
- **Proposed architecture:** (a) require **client certificates**: each node presents the Ed25519
  cert derived from its identity key (§4.1); server validates against the signed/peer-table view;
  replace `with_no_client_auth()` (`relay.rs:197`) with mutual TLS. (b) Generate/persist the
  relay certificate from the node identity key so it is stable and pinnable (TOFU: first-seen
  fingerprint pinned in the peer table). (c) Bind `route_command` to the authenticated client
  identity: only the owner of a session may route it. (d) Optionally wrap relay payloads in the
  existing Noise channel (`stdlib/crypto.rs:3590`) for defense-in-depth.
- **Integration point/files:** `relay.rs` (tls config at `:183-214`, accept path at `:61-75`,
  `route_command` at `:98-128`); `coordinator.rs`/`peertable.rs` for cert trust store.
- **Dependencies:** existing `rcgen`/`rustls`/`quinn` (already in `relay.rs`), existing Ed25519.
- **Privacy+security effect:** blocks unauthorized CDP injection and session impersonation;
  stable pinnable identity reduces MITM. TLS encrypts in transit (already present via quinn).
- **Tradeoffs:** mutual TLS adds a handshake + cert-bootstrap step; self-signed client certs are
  only as trustworthy as the first-seen (TOFU) anchor — pair with §4.2 connect-back and §4.3
  pinned seeds to bootstrap the trust store without a central CA.
- **Migration difficulty:** MEDIUM. TLS config change is localized; relay tests
  (`relay.rs:216-288`) need client-cert fixtures.
- **Validation:** negative tests: unauthenticated client rejected; client with wrong key rejected;
  non-owner cannot route another's session; owner can route.

### 4.6 Diversity-aware multi-hop / relay directory integrity (route & hosting concentration)
- **Existing state:** `RelayDirectory` empty (`directory.rs:48-57`); single hardcoded relay in
  `stdlib/transfer_net.rs:259` (agent02 finding); signaling client real.
- **Problem:** if/when a WAN relay/directory is used, a single directory is a malicious-directory
  and concentration point (§3.3, §3.7).
- **Proposed architecture:** when multi-hop routing or WAN relay is enabled, require the path to
  traverse nodes with **distinct ASN + country** (no two hops in the same hosting provider), and
  require relay descriptors to be **signed by the relay's node key** and cross-confirmed by ≥2
  directories where available. This is Tallow's analog of Tor path selection (distinct guard/middle/
  exit, no same-ASN rule) and I2P's netDb (signed router-info, floodfill replication).
- **Integration point/files:** `tallow-net/src/relay/directory.rs` (signed descriptors +
  multi-directory fetch), `tallow-net/src/transport/connection.rs` (path diversity filter),
  `scheduler.rs`/`diversity.rs` (per-hop ASN/country distinctness).
- **Dependencies:** existing signaling client, relay client/resolve, ASN data.
- **Privacy+security effect:** prevents a single compromised host or country from controlling an
  entire path; resists geographic correlation.
- **Tradeoffs:** multi-hop + diversity raises latency and limits relay availability; more
  directories = more trust anchors to maintain. Keep as opt-in for WAN/high-anonymity mode.
- **Migration difficulty:** HIGH (touches transport + relay + scheduling), but only if WAN
  multi-hop is actually enabled — currently the relay directory is empty and the module is
  unwired, so this is future-proofing.
- **Validation:** integration tests that force same-ASN hops to be rejected; signed-descriptor
  verification tests.

### 4.7 Anti-Sybil resource proofs beyond identity (defense-in-depth)
- **Existing state:** none.
- **Problem:** even with key-bound identity, an attacker with many keys can still Sybil; identity
  alone is insufficient (classic Sybil result: without a resource proof, a pseudonymous network
  cannot bound identities).
- **Proposed architecture:** stack **stake-independent** resource proofs:
  1. **IP-space diversity:** require that nodes claiming membership map to **distinct /24s**
     (a single /24 cannot host the whole cluster's "independent" nodes); a lightweight
     connect-back records the real source IP.
  2. **Proof-of-work on admission:** a small, tunable PoW per node-join (CPU cost) so minting
     thousands of identities costs real compute. This is stake-independent (CPU, not tokens).
  3. **Uptime/bandwidth credit** (from §4.2): accumulated liveness earns trust weight, so a
     brand-new Sybil farm starts at zero trust.
- **Integration point/files:** `proof.rs` (§4.2) extended with PoW + /24 dedup; `peertable.rs`
  (§4.3) applies per-/24 caps; `coordinator.rs` weights trust by credit.
- **Dependencies:** existing crypto (hash for PoW), existing connect-back.
- **Privacy+security effect:** raises the real-world cost of a Sybil farm substantially without
  any token; caps any single hosting block from dominating.
- **Tradeoffs:** PoW adds join latency/CPU; /24 caps reduce the pool on NAT-heavy or cloud-bursty
  nodes; IP-based proofs can be gamed with IPv6 (use /48 for v6). Use modest parameters — the
  goal is *cost*, not airtight prevention.
- **Migration difficulty:** MEDIUM (new proof logic, no transport change).
- **Validation:** unit tests: two nodes behind one /24 cannot both join as independent;
  PoW difficulty verified; credit accumulates with uptime.

### 4.8 (Future) Strengthen the DHT (I2P netDb model)
- **Existing state:** rudimentary DHT — UDP broadcast to a static peer list, in-memory store, no
  Kademlia routing/buckets (`stdlib/transfer.rs:979-1060`).
- **Problem:** as a rendezvous it is poisonable and has no identity; not usable as a robust
  directory today.
- **Proposed architecture (future, not near-term):** migrate to a keyed Kademlia-style DHT where
  **router-info records are signed by node keys** (I2P netDb model), with replication to a bounded
  set of floodfill nodes; discovery (§4.3) uses it as one more signed source. Explicitly **avoid**
  a *public* Kademlia DHT for rendezvous (leaks node IPs + query metadata — same conclusion as
  agent02 §1).
- **Integration point/files:** `stdlib/transfer.rs` DHT fns; new `tallow-net/src/discovery/dht.rs`.
- **Dependencies:** existing crypto.
- **Privacy+security effect:** signed records prevent discovery poisoning; bounded replication
  resists selective eclipse.
- **Tradeoffs:** real Kademlia is a large build; keep private/consortium membership to preserve
  privacy. Defer — ranked last.
- **Migration difficulty:** HIGH.
- **Validation:** N/A until implemented.

---

## 5. Recommended Phased Roadmap (lowest risk → highest value)

| Phase | Work | Defends against | Effort |
|---|---|---|---|
| **P1 (foundation)** | Ed25519 node identity; sign heartbeats/descriptors (§4.1, §4.2 part) | Sybil, impersonation, topology manipulation | MEDIUM |
| **P2 (trust)** | PeerTable multi-source + pinned bootstrap set + connect-back proof (§4.3, §4.2) | Eclipse, discovery poisoning, malicious directory | MEDIUM |
| **P3 (transport)** | Mutual-TLS relay + owner-bound sessions (§4.5) | Impersonation, CDP injection | MEDIUM |
| **P4 (selection)** | Keyed rendezvous hashing + diversity-aware selection + ASN//24/country caps (§4.4, §4.7) | Topology manipulation, route/geo/hosting concentration | MEDIUM |
| **P5 (hardening)** | PoW admission + /24 dedup + uptime credit (§4.7); multi-hop diversity (§4.6) | Sybil-at-scale, concentration | MEDIUM-HIGH |
| **P6 (future)** | Keyed Kademlia DHT (I2P netDb model) (§4.8) | Rendezvous robustness | HIGH |

**Also mandatory:** wire the module. P1 should land **with** the production wiring that currently
makes the whole subsystem dormant (otherwise hardening dead code is wasted). Verify a caller in
`pool.rs` or the CLI constructs `PoolDiscovery`/`NodeCoordinator` under the existing `[distributed]`
config (`src/browser/config/pool_conf.rs:21-26`, currently `enabled=false`).

---

## 6. Top 5 Decentralized-Hardening Steps (prioritized)

1. **Add Ed25519 node identity and sign everything** (§4.1): make `node_id` a function of a
   persisted Ed25519 public key; sign every `NodeInfo`/heartbeat/descriptor. This single change
   neutralizes Sybil-by-name, node impersonation, and unkeyed topology manipulation, and
   unlocks all other defenses. Reuse existing `src/crypto.rs` Ed25519. **Wire the module at the
   same time** (currently `pub mod distributed;` is the only reference, `src/browser/mod.rs:29`).
2. **Require mutual TLS on the CDP relay** (§4.5): replace `with_no_client_auth()`
   (`relay.rs:197`) with client-cert auth; bind `route_command` to the authenticated owner. Blocks
   unauthorized CDP injection and session hijack.
3. **Multi-source PeerTable + pinned bootstrap set + connect-back proof** (§4.3, §4.2): fuse
   manual/mDNS/DNS-SD/signaling/relay-directory into one view, never evict out-of-band seeds,
   require multi-source agreement or verified connect-back before a node is trusted, cap per-source
   node counts. Kills eclipse and discovery poisoning.
4. **Keyed rendezvous hashing + diversity-aware selection** (§4.4): replace the
   attacker-chosen `DefaultHasher` ring with `H(domain || node_pubkey)` highest-random-weight
   selection; add ASN/country//24 caps and a diversity bonus to `best_node`. Fixes topology
   manipulation and route/geo/hosting concentration while keeping domain-pinning intact.
5. **Add stake-independent anti-Sybil resource proofs** (§4.7, §4.2): PoW-per-join + distinct-/24
   requirement + uptime/bandwidth credit, so a Sybil farm costs real CPU/IP/time. No tokens.

---

## 7. Cross-Cutting Privacy & Security Effects (summary)

- **Privacy preserved / improved:** node keys are public; no secret key material is added to
  messages. Diversity-aware selection *reduces* per-ASN/country correlation of a target's traffic
  — a privacy win. Uptime/bandwidth credit uses only coarse, non-identifying resource signals.
  The existing unlinkability posture in `lan.rs` (truncated `fp`, randomized hostname
  `lan.rs:59-62`, room-code prefix `lan.rs:74-76`) is orthogonal: it protects *one-shot LAN peer
  transfers*, whereas stable cluster identity is a *different mode* that should be explicitly
  opt-in and clearly separated.
- **Linkability tradeoff:** stable node identity across restarts is a cross-session linkability
  anchor. This is *necessary* for a trusted cluster and is the explicit cost of anti-Sybil. Keep
  ephemeral identity for casual LAN use; reserve stable identity for configured pools.
- **No token economics:** all proposed proofs are CPU/bandwidth/time/IP-space based, consistent
  with the requirement to avoid tokens unless technically justified. None is justified here.

---

## 8. Flags / Caveats

- **FLAG-1 (HIGH):** The distributed subsystem is **unwired** — only `pub mod distributed;`
  (`src/browser/mod.rs:29`); no production caller. Hardening it before wiring is wasted unless P1
  also activates it. Confirm wiring intent before implementing P1-P5.
- **FLAG-2 (HIGH):** `CdpRelay` now has a **real QUIC listener** (`relay.rs:43-78`) with
  **`with_no_client_auth()`** (`relay.rs:197`) — this differs from GROUND-TRUTH's "stub" note
  (`GROUND-TRUTH.md:76`). If/when it is wired, it will accept unauthenticated CDP commands. Fix in
  P3 before any wiring exposes it.
- **FLAG-3 (MEDIUM):** Scheduler uses **`DefaultHasher`** (SipHash without a secret key) keyed by
  attacker-chosen `node_id` (`scheduler.rs:68-100`) — predictable, manipulable ring. Replace with
  keyed rendezvous hashing (P4). Do not ship domain-pinning on this ring.
- **FLAG-4 (MEDIUM):** `NodeInfo` carries **no ASN/country/host metadata** (`coordinator.rs:21-27`);
  `max_browsers` hardcoded `4` (`discovery.rs:94,143`). Diversity-aware selection (P4) and
  capacity proofs (P2) require these fields.
- **FLAG-5 (MEDIUM):** Relay directory is **empty** (`directory.rs:48-57`) and there is a single
  hardcoded relay `relay.tallow-lang.org:6880` (`stdlib/transfer_net.rs:259`) — a single point of
  trust if WAN relay is enabled. Address via §4.6 before shipping WAN mode.
- **FLAG-6 (INFO):** DHT is rudimentary (`stdlib/transfer.rs:979-1060`); not a near-term blocker
  for the browser pool. Deferred to P6.
- **FLAG-7 (INFO):** No external primary-source page could be re-fetched in this run (web-extract
  backend returned "search-only"); Tor/I2P facts rest on established public specifications and
  authoritative project docs confirmed by search titles. Marked `UNVERIFIED` where they materially
  affect a design (none do — the designs rest on Tallow's own source + well-established principles).

---

## 9. References

- Tallow source (verified): `src/browser/distributed/{discovery,coordinator,scheduler,registry,relay,mod}.rs`;
  `src/browser/mod.rs:29`; `src/browser/config/pool_conf.rs:21-26`; `crates/tallow-net/src/discovery/{mdns,lan,dns_sd}.rs`;
  `crates/tallow-net/src/relay/directory.rs`; `crates/tallow-net/src/signaling/{client,protocol}.rs`;
  `stdlib/transfer.rs:979-1060`; `stdlib/crypto.rs:3590`; `src/crypto.rs`, `src/share.rs:105`.
- GROUND-TRUTH: `docs/mega/tallow-1000x-upgrade-2026/GROUND-TRUTH.md` (§2.4 distributed/relay stub,
  §2.7 Ed25519/X25519 real).
- Tor: Directory authorities & consensus voting; Guard-node selection & Guard flag
  (path-spec/guard-nodes); relay identity (Ed25519) & flags/bandwidth weighting (community docs,
  spec — `UNVERIFIED` live-fetch).
- I2P: netDb / floodfill / signed router-info; peer profiling & selection (i2p.net docs —
  `UNVERIFIED` live-fetch).
- Sybil & eclipse: Sybil (Douceur 2002) identity-forgery result; eclipse-attack countermeasures
  literature (mint-fake-identities → flood peer table → monopoly outbound connections).
- Consistent/rendezvous hashing: ring vs. highest-random-weight tradeoffs (attacker-adjustable
  positions vs. identity-bound weight).
