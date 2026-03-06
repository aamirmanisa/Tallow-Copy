# Roadmap: Nixe Programming Language

## Milestones

- **v0.2 Browser Automation + AI Cognitive Architecture** -- Phases 1-10 (shipped 2026-03-04)
- **v0.3 Package Ecosystem + Stdlib Runtime** -- Phases 11-17 (shipped 2026-03-05)
- **v0.4 Security Intelligence Platform** -- Phases 18-31 (in progress)

## Phases

<details>
<summary>v0.2 Browser Automation + AI Cognitive Architecture (Phases 1-10) -- SHIPPED 2026-03-04</summary>

- [x] Phase 1: Browser Foundation (3/3 plans) -- completed 2026-03-03
- [x] Phase 2: Browser Core Interaction (3/3 plans) -- completed 2026-03-03
- [x] Phase 3: Browser Stealth & Network (3/3 plans) -- completed 2026-03-03
- [x] Phase 4: Browser Sessions, Pools & Advanced (5/5 plans) -- completed 2026-03-03
- [x] Phase 5: Browser Codegen & Integration (3/3 plans) -- completed 2026-03-04
- [x] Phase 6: Agent Foundation (5/5 plans) -- completed 2026-03-04
- [x] Phase 7: Agent Memory & Reasoning (3/3 plans) -- completed 2026-03-04
- [x] Phase 8: Agent Replication & Communication (2/2 plans) -- completed 2026-03-04
- [x] Phase 9: Agent Intelligence (3/3 plans) -- completed 2026-03-04
- [x] Phase 10: Agent Production (3/3 plans) -- completed 2026-03-04

**Full details:** `.planning/milestones/v0.2-ROADMAP.md`

</details>

<details>
<summary>v0.3 Package Ecosystem + Stdlib Runtime (Phases 11-17) -- SHIPPED 2026-03-05</summary>

- [x] Phase 11: Stdlib Dispatch Infrastructure (2/2 plans) -- completed 2026-03-05
- [x] Phase 12: Core Stdlib Modules (5/5 plans) -- completed 2026-03-05
- [x] Phase 13: Extended Stdlib Modules (3/3 plans) -- completed 2026-03-05
- [x] Phase 14: Package Manager Core (3/3 plans) -- completed 2026-03-05
- [x] Phase 15: Package Manager CLI (2/2 plans) -- completed 2026-03-05
- [x] Phase 16: Codegen Stdlib (2/2 plans) -- completed 2026-03-05
- [x] Phase 17: Performance Optimization (2/2 plans) -- completed 2026-03-05

**Full details:** `.planning/milestones/v0.3-ROADMAP.md`

</details>

### v0.4 Security Intelligence Platform

**Milestone Goal:** Make Nixe the definitive language for security research, intelligence gathering, and privacy-preserving computation -- with every operation compiler-enforced for legality and privacy.

- [ ] **Phase 18: Binary Hardening** - LLVM-level CFI, shadow stacks, canaries, W^X for attack-resistant binaries
- [ ] **Phase 19: Core Networking** - QUIC/HTTP3, DNS-over-HTTPS, JA3 fingerprint control, WebSocket, Tor integration
- [ ] **Phase 20: OSINT Type System** - Target types, subdomain enumeration, tech fingerprinting, domain/email intel, document metadata
- [ ] **Phase 21: Privacy & Consent** - Differential privacy with epsilon tracking, consent types, jurisdiction enforcement, erasability, PIA generation
- [ ] **Phase 22: Intelligence Platform** - IntelGraph entity graph, IOC enrichment, WebArchive, port scanning, ScanDB, OPSEC profiles, intelligence reporting
- [ ] **Phase 23: Stealth & Advanced Networking** - Proxy chaining, WireGuard, packet capture, gRPC, mTLS identity, traffic shaping, censorship resistance
- [ ] **Phase 24: Supply Chain & Audit** - SBOM generation, reproducible builds, dependency signing, seccomp sandboxing, tamper-evident logs, data lineage
- [ ] **Phase 25: Security Compiler Passes** - Constant-time verification, contract programming, property-based testing, k-anonymity, synthetic data, AI Act compliance
- [ ] **Phase 26: Stdlib & Package Evolution** - Workspace support, hosted registry, legal propagation, interface files, script runner, fs.watch, io_uring, HTML parsing, ML-DSA, raw sockets
- [ ] **Phase 27: Language Evolution** - Self-hosting, async runtime, generics codegen, trait system, testing framework, cross-compilation, WebAssembly, macOS
- [ ] **Phase 28: Research Security** - ZK proof circuits, SGX/TDX enclaves, ARM MTE, CHERI capabilities, homomorphic encryption, MPC, mesh networking
- [ ] **Phase 29: Core Cryptography Suite** - PQC extended (SLH-DSA, FALCON, FrodoKEM, Classic McEliece), symmetric extensions (AEGIS, AES-GCM-SIV, XChaCha20), key infrastructure (HSM, HKDF, X.509, PASETO)
- [ ] **Phase 30: Advanced Signatures & Protocols** - Threshold signatures (FROST), blind/ring/group/BLS/multi-signatures, Noise Framework, Signal Protocol, OPAQUE/SRP/SPAKE2
- [ ] **Phase 31: Privacy Cryptography & Advanced Primitives** - VRF, Bulletproofs, searchable encryption, FPE, anonymous credentials, oblivious transfer, PSI, OPRF, Shamir secret sharing, DKG

## Phase Details

### Phase 18: Binary Hardening
**Goal**: Compiled Nixe binaries resist exploitation through hardware and compiler-enforced memory safety mechanisms
**Depends on**: Nothing (first v0.4 phase, builds on existing LLVM codegen)
**Requirements**: HARDEN-01, HARDEN-02, HARDEN-03, HARDEN-04
**Success Criteria** (what must be TRUE):
  1. `nixe build --release` produces binaries with LLVM CFI metadata on all indirect call sites, verified via `llvm-objdump`
  2. Shadow stack protection is emitted for all functions, protecting return addresses from ROP attacks
  3. Stack canaries are present on all non-leaf functions (`-fstack-protector-strong` equivalent in emitted IR)
  4. No memory page in the emitted binary is simultaneously writable and executable (W^X verified via PE/ELF analysis)
**Plans**: TBD

Plans:
- [ ] 18-01: CFI metadata and shadow stack IR emission
- [ ] 18-02: Stack canaries and W^X enforcement

### Phase 19: Core Networking
**Goal**: Users can make QUIC/HTTP3 connections, encrypt DNS, control TLS fingerprints, use WebSockets, and route through Tor -- all as first-class language types
**Depends on**: Phase 18 (hardened binary foundation)
**Requirements**: NET-01, NET-02, NET-03, NET-04, NET-09
**Success Criteria** (what must be TRUE):
  1. `QuicStream.connect(url)` establishes QUIC/HTTP3 connections with 0-RTT support, returning typed responses
  2. `@dns_policy(.doh)` annotation causes all DNS lookups in annotated functions to go through DNS-over-HTTPS
  3. `@fingerprint(.chrome_120)` produces a TLS ClientHello matching Chrome 120's JA3/JA4 hash
  4. `WebSocket.connect(url)` sends and receives typed messages with automatic reconnection
  5. `TorPool` routes traffic through Tor with circuit management and `OnionAddr` for hidden services
**Plans**: TBD

Plans:
- [ ] 19-01: QUIC/HTTP3 and WebSocket primitives
- [ ] 19-02: DNS-over-HTTPS and JA3/JA4 fingerprint control
- [ ] 19-03: Tor integration and TorPool type

### Phase 20: OSINT Type System
**Goal**: Security researchers have typed intelligence primitives for targets, domains, emails, and documents -- with provenance tracking and privacy enforcement
**Depends on**: Phase 19 (networking primitives for DNS/HTTP operations)
**Requirements**: OSINT-01, OSINT-02, OSINT-03, OSINT-04, OSINT-05, OSINT-06
**Success Criteria** (what must be TRUE):
  1. `Target.domain("example.com")` creates a typed intelligence seed that tracks provenance through all derived operations
  2. `target.enumerate_subdomains(sources: [.ct_logs, .dns_brute])` returns typed subdomain results from multiple sources
  3. `TechStack.detect(url)` identifies web technologies (frameworks, servers, CMS) with typed result structs
  4. `DomainIntel.whois()` and `ASNIntel.lookup()` return typed domain/IP/ASN intelligence data
  5. `bytes.parse_document().metadata` extracts PDF/Office/EXIF metadata with private type enforcement on PII fields
**Plans**: TBD

Plans:
- [ ] 20-01: Target type hierarchy and provenance tracking
- [ ] 20-02: Subdomain enumeration and tech fingerprinting
- [ ] 20-03: Domain/email intelligence and document metadata extraction

### Phase 21: Privacy & Consent
**Goal**: Users can enforce differential privacy budgets, consent chains, jurisdiction rules, and erasability at compile time -- making GDPR/CCPA violations impossible
**Depends on**: Phase 18 (binary hardening for secure data handling)
**Requirements**: PRIV-01, PRIV-02, PRIV-03, PRIV-04, PRIV-05, PRIVX-01, PRIVX-02, PRIVX-05
**Success Criteria** (what must be TRUE):
  1. `@epsilon(0.1)` annotation tracks differential privacy budget per function, and compiler warns when cumulative budget approaches a configurable limit
  2. `data.add_noise(epsilon: 0.1)` applies Laplace or Gaussian noise as built-in primitives
  3. `Consent<T>` wrapper type prevents data access without valid consent chain; consent withdrawal propagates to all derived values
  4. `@jurisdiction(.eu)` on types causes cross-border data transfer to be a compile error without adequacy decision
  5. `@erasable` type qualifier tracks all copies, and `purge(user_id)` guarantees deletion across all storage locations
**Plans**: TBD

Plans:
- [ ] 21-01: Differential privacy epsilon tracking and noise mechanisms
- [ ] 21-02: Consent types and privacy budget accounting
- [ ] 21-03: Jurisdiction enforcement, erasability tracking, and PIA generation

### Phase 22: Intelligence Platform
**Goal**: Analysts can build typed intelligence graphs, enrich IOCs, query web archives, scan authorized networks, and produce structured intelligence reports -- all with compile-time scope enforcement
**Depends on**: Phase 20 (OSINT type system provides base types)
**Requirements**: OSINT-07, OSINT-08, OSINT-09, OSINT-10, OSINT-11, OSINT-12, OSINT-13
**Success Criteria** (what must be TRUE):
  1. `IntelGraph` stores typed entities with Admiralty confidence codes, supports graph traversal, and exports to STIX 2.1 format
  2. `ioc.enrich(sources: [.virustotal, .abuseipdb])` returns unified threat intelligence from multiple API sources
  3. `Scanner.syn_scan(range, ports)` performs port scanning with `ScanScope` compile-time enforcement -- scanning outside authorized CIDR is a compile error
  4. `@opsec(profile: "alpha")` prevents cross-profile resource sharing at compile time
  5. `IntelReport.build {}` produces typed intelligence reports with confidence scoring and multi-format export (STIX/PDF/HTML)
**Plans**: TBD

Plans:
- [ ] 22-01: IntelGraph with typed entities and STIX 2.1 export
- [ ] 22-02: IOC enrichment and web archive integration
- [ ] 22-03: Port scanning with ScanScope, ScanDB, OPSEC profiles, and reporting

### Phase 23: Stealth & Advanced Networking
**Goal**: Users can chain proxies, tunnel through WireGuard, capture packets, serve gRPC, shape traffic, and resist censorship -- with identity compartmentalization
**Depends on**: Phase 19 (core networking types)
**Requirements**: NET-05, NET-06, NET-07, NET-08, NET-10, NET-11, NET-12
**Success Criteria** (what must be TRUE):
  1. `ProxyChain([socks5, http, tor])` routes traffic through multi-hop chains with per-hop rotation
  2. `Tunnel.wireguard(endpoint, key)` creates first-class WireGuard VPN tunnel connections
  3. `PacketCapture.start(interface)` captures network packets as typed Nixe values with protocol dissection
  4. `@identity` annotation attaches SPIFFE identity to connections for mTLS/zero-trust verification
  5. `Transport.obfs4()` / `.meek()` / `.snowflake()` pluggable transports work for censorship resistance
**Plans**: TBD

Plans:
- [ ] 23-01: Proxy chaining and WireGuard tunnels
- [ ] 23-02: Packet capture and gRPC support
- [ ] 23-03: Traffic shaping, mTLS identity, and censorship resistance transports

### Phase 24: Supply Chain & Audit
**Goal**: Nixe projects produce verifiable software supply chain artifacts, with tamper-evident audit trails and data lineage tracking
**Depends on**: Phase 18 (binary hardening), Phase 21 (privacy tracking for lineage)
**Requirements**: HARDEN-05, HARDEN-06, HARDEN-07, AUDIT-01, AUDIT-02, AUDIT-03
**Success Criteria** (what must be TRUE):
  1. `nixe sbom` generates CycloneDX or SPDX bill of materials listing all Rust crate and Nixe package dependencies
  2. Building the same source with the same nixe version produces byte-identical binary output
  3. Published packages carry Sigstore/cosign signatures with SLSA provenance attestation
  4. `@sandbox` annotation restricts a function's available syscalls via seccomp-bpf at runtime (Linux)
  5. Audit logs use hash-chained Merkle tree structure, and every data value carries a provenance chain tracking origin, transformations, and handlers
**Plans**: TBD

Plans:
- [ ] 24-01: SBOM generation and reproducible builds
- [ ] 24-02: Dependency signing and seccomp sandboxing
- [ ] 24-03: Tamper-evident logging and data lineage tracking

### Phase 25: Security Compiler Passes
**Goal**: The compiler verifies constant-time cryptographic code, enforces function contracts, supports property-based testing, and provides anonymization and regulatory compliance primitives
**Depends on**: Phase 21 (privacy types), Phase 24 (audit infrastructure)
**Requirements**: SECPASS-01, SECPASS-02, SECPASS-03, PRIVX-03, PRIVX-04, PRIVX-06
**Success Criteria** (what must be TRUE):
  1. Constant-time compiler pass rejects cryptographic functions with secret-dependent branches or variable-time memory access patterns
  2. `@requires` / `@ensures` / `@invariant` annotations cause compile-time verification of function pre/post conditions
  3. `@property fn(x: i32) { assert(...) }` runs property-based tests via `nixe test` with random input generation
  4. `data.anonymize(k: 5)` generalizes/suppresses data until k-anonymous; `Dataset.synthesize(schema, n: 1000)` generates synthetic data with zero PII
  5. `@ai_risk_level(.high)` annotation classifies AI systems per EU AI Act requirements
**Plans**: TBD

Plans:
- [ ] 25-01: Constant-time verification pass
- [ ] 25-02: Contract programming and property-based testing
- [ ] 25-03: k-anonymity, synthetic data, and AI Act compliance

### Phase 26: Stdlib & Package Evolution
**Goal**: The standard library and package manager support workspaces, a hosted registry, filesystem watching, HTML parsing, ML-DSA signatures, raw sockets, and cross-package legal propagation
**Depends on**: Phase 24 (supply chain for package signing), Phase 19 (networking for registry)
**Requirements**: PKGX-01, PKGX-02, PKGX-03, PKGX-04, PKGX-05, STDX-01, STDX-02, STDX-03, STDX-04, STDX-05
**Success Criteria** (what must be TRUE):
  1. Workspace `nixe.toml` manages multiple packages with shared lockfile and inter-package dependencies
  2. `pkg.nixe-lang.org` serves packages for `nixe add`, `nixe publish`, and `nixe search`
  3. `@legal` requirements compose through transitive dependencies -- importing a package with `@legal(basis: .consent)` propagates that requirement to the consumer
  4. `fs.watch(path)` delivers filesystem change notifications; `html.parse(str).select(".class")` returns typed DOM nodes
  5. `net.listen()` creates raw TCP/UDP socket servers; ML-DSA post-quantum signatures work for generation and verification
**Plans**: TBD

Plans:
- [ ] 26-01: Workspace support and hosted registry server
- [ ] 26-02: Legal propagation and package interface files
- [ ] 26-03: Script runner and stdlib extensions (fs.watch, io_uring, HTML, ML-DSA, raw sockets)

### Phase 27: Language Evolution
**Goal**: The Nixe language gains async/await, generics in compiled code, a trait system, a real testing framework, cross-compilation, WebAssembly output, macOS support, and self-hosting
**Depends on**: Phase 18 (codegen hardening), Phase 26 (stdlib foundation)
**Requirements**: LANG-01, LANG-02, LANG-03, LANG-04, LANG-05, LANG-06, LANG-07, LANG-08
**Success Criteria** (what must be TRUE):
  1. `async fn` and `await` work with io_uring (Linux) or IOCP (Windows) backend for concurrent I/O
  2. Generic functions and structs compile to native code via LLVM monomorphization
  3. Trait definitions with `impl Trait for Type` enable polymorphism with compile-time dispatch
  4. `nixe test` discovers and runs `.nx` test files with assertions, setup/teardown, and coverage reporting
  5. `nixe build --target arm64-linux` cross-compiles, `nixe build --target wasm` emits WebAssembly, `nixe build` works on macOS, and the Nixe compiler can compile itself
**Plans**: TBD

Plans:
- [ ] 27-01: Async runtime with io_uring/IOCP backend
- [ ] 27-02: Generics codegen (LLVM monomorphization) and trait system
- [ ] 27-03: Testing framework with assertions, setup/teardown, and coverage
- [ ] 27-04: Cross-compilation, WebAssembly target, and macOS support
- [ ] 27-05: Self-hosting bootstrap (Nixe compiler in Nixe)

### Phase 28: Research Security
**Goal**: Nixe supports cutting-edge security primitives -- zero-knowledge proofs, trusted execution, hardware memory safety, homomorphic encryption, multi-party computation, and mesh networking
**Depends on**: Phase 25 (security compiler passes), Phase 23 (advanced networking)
**Requirements**: ADVSEC-01, ADVSEC-02, ADVSEC-03, ADVSEC-04, PRIVX-07, PRIVX-08, NET-13
**Success Criteria** (what must be TRUE):
  1. Annotated Nixe functions compile to ZK-SNARK/STARK circuits for zero-knowledge proof generation and verification
  2. `@enclave` annotation marks code for SGX/TDX trusted execution environments with attestation support
  3. ARM MTE integration detects use-after-free at hardware level; CHERI capability pointers enforce spatial/temporal memory safety
  4. `encrypted<T>` type enables computation on ciphertext without decryption; `@mpc` annotation enables secret sharing across N parties
  5. `MeshNode` type provides peer-to-peer overlay networking with gossip protocol and DHT
**Plans**: TBD

Plans:
- [ ] 28-01: Zero-knowledge proof circuit compilation
- [ ] 28-02: SGX/TDX enclaves and ARM MTE/CHERI capabilities
- [ ] 28-03: Homomorphic encryption and secure multi-party computation
- [ ] 28-04: Mesh networking with gossip and DHT

### Phase 29: Core Cryptography Suite
**Goal**: Nixe ships the most comprehensive cryptographic primitive library of any systems language -- every NIST-standardized PQC algorithm, nonce-misuse-resistant AEAD, hardware-accelerated ciphers, and full key infrastructure
**Depends on**: Phase 18 (binary hardening), Phase 26 (stdlib for crypto module hosting)
**Requirements**: PQC-01, PQC-02, PQC-03, PQC-04, PQC-05, KINF-01, KINF-02, KINF-03, KINF-04, KINF-05, SYM-01, SYM-02, SYM-03, SYM-04, SYM-05, SYM-06
**Success Criteria** (what must be TRUE):
  1. SLH-DSA, FALCON, FrodoKEM, and Classic McEliece all generate keys, sign/encapsulate, and verify/decapsulate with NIST KAT vectors passing
  2. `KeyExchange.hybrid(.ml_kem_768, .x25519)` produces a shared secret combining both PQC and classical algorithms
  3. AES-GCM-SIV, AEGIS-128L/256, and XChaCha20-Poly1305 encrypt/decrypt with test vectors, and AEGIS achieves >2x throughput vs AES-GCM on AES-NI hardware
  4. HKDF, AES-KW, KMAC, TupleHash, ParallelHash, SipHash, and Poly1305 all produce correct output per their respective RFCs/NIST specs
  5. `Hsm.connect(slot)` interfaces with PKCS#11 hardware; `Cert.generate()` creates X.509 certificates; `Paseto.v4_local()` produces valid PASETO tokens
**Plans**: TBD

Plans:
- [ ] 29-01: PQC extended algorithms (SLH-DSA, FALCON, FrodoKEM, Classic McEliece, hybrid KE)
- [ ] 29-02: Symmetric extensions (AES-GCM-SIV, AEGIS, XChaCha20, SHA-3 derived, SipHash, Poly1305)
- [ ] 29-03: Key infrastructure (HSM/PKCS#11, key wrapping, HKDF, X.509, PASETO)

### Phase 30: Advanced Signatures & Protocols
**Goal**: Nixe supports every major signature scheme (threshold, blind, ring, group, BLS, multi) and every critical key exchange protocol (Noise, Signal, OPAQUE, SRP, SPAKE2) as first-class primitives
**Depends on**: Phase 29 (core crypto primitives for underlying operations)
**Requirements**: TSIG-01, TSIG-02, TSIG-03, TSIG-04, TSIG-05, TSIG-06, CPROT-01, CPROT-02, CPROT-03, CPROT-04, CPROT-05
**Success Criteria** (what must be TRUE):
  1. FROST t-of-n threshold signing produces valid Schnorr signatures with DKG, and no single party can sign alone
  2. Blind signatures, ring signatures, and group signatures each produce valid signatures with their respective anonymity properties verified
  3. BLS signature aggregation combines N signatures into 1 that verifies against all N public keys; MuSig2 produces standard Schnorr signatures from multi-party signing
  4. `NoiseSession.handshake(.XX)` completes Noise protocol handshake and establishes encrypted channel; Signal Protocol Double Ratchet maintains forward secrecy across message chains
  5. OPAQUE registration/login never exposes password to server (verified by protocol trace); SRP and SPAKE2/CPace complete zero-knowledge password authentication
**Plans**: TBD

Plans:
- [ ] 30-01: Threshold signatures (FROST with DKG) and multi-signatures (MuSig2)
- [ ] 30-02: Blind, ring, group, and BLS signatures with pairing infrastructure
- [ ] 30-03: Noise Framework, Signal Protocol, and PAKE family (OPAQUE, SRP, SPAKE2/CPace)

### Phase 31: Privacy Cryptography & Advanced Primitives
**Goal**: Nixe provides cutting-edge privacy-preserving cryptographic primitives -- verifiable randomness, zero-knowledge range proofs, encrypted search, format-preserving encryption, anonymous credentials, and foundational MPC building blocks
**Depends on**: Phase 29 (core crypto), Phase 30 (protocol building blocks for OT/OPRF)
**Requirements**: APRIM-01, APRIM-02, APRIM-03, APRIM-04, APRIM-05, APRIM-06, PCRYP-01, PCRYP-02, PCRYP-03, PCRYP-04
**Success Criteria** (what must be TRUE):
  1. `vrf.prove(sk, input)` produces verifiable pseudorandom output; `vrf.verify(pk, input, proof)` confirms correctness without revealing the secret key
  2. Bulletproofs prove a committed value lies in [0, 2^64) without revealing it, with no trusted setup; proof size is logarithmic in range
  3. Searchable encryption enables keyword search over encrypted data; FPE FF1/FF3-1 encrypts credit card numbers to other valid credit card numbers
  4. Anonymous credentials allow selective attribute disclosure (prove age > 18 without revealing DOB); oblivious transfer delivers exactly 1-of-N messages without sender learning which
  5. PSI computes set intersection without revealing non-intersecting elements; OPRF evaluates PRF on client input without server learning input; Shamir splits secrets into t-of-n shares; DKG generates shared keys without trusted dealer
**Plans**: TBD

Plans:
- [ ] 31-01: VRF and Bulletproofs range proofs
- [ ] 31-02: Searchable encryption, FPE, anonymous credentials, and oblivious transfer
- [ ] 31-03: PSI, OPRF, Shamir secret sharing, and distributed key generation

## Progress

**Execution Order:**
Phases execute in numeric order: 18 -> 19 -> 20 -> ... -> 31

| Phase | Milestone | Plans Complete | Status | Completed |
|-------|-----------|----------------|--------|-----------|
| 1-10 | v0.2 | 33/33 | Complete | 2026-03-04 |
| 11-17 | v0.3 | 19/19 | Complete | 2026-03-05 |
| 18. Binary Hardening | v0.4 | 0/2 | Not started | - |
| 19. Core Networking | v0.4 | 0/3 | Not started | - |
| 20. OSINT Type System | v0.4 | 0/3 | Not started | - |
| 21. Privacy & Consent | v0.4 | 0/3 | Not started | - |
| 22. Intelligence Platform | v0.4 | 0/3 | Not started | - |
| 23. Stealth & Advanced Networking | v0.4 | 0/3 | Not started | - |
| 24. Supply Chain & Audit | v0.4 | 0/3 | Not started | - |
| 25. Security Compiler Passes | v0.4 | 0/3 | Not started | - |
| 26. Stdlib & Package Evolution | v0.4 | 0/3 | Not started | - |
| 27. Language Evolution | v0.4 | 0/5 | Not started | - |
| 28. Research Security | v0.4 | 0/4 | Not started | - |
| 29. Core Cryptography Suite | v0.4 | 0/3 | Not started | - |
| 30. Advanced Signatures & Protocols | v0.4 | 0/3 | Not started | - |
| 31. Privacy Cryptography & Advanced Primitives | v0.4 | 0/3 | Not started | - |
