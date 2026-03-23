# Roadmap: Tallow Programming Language

## Milestones

- **v0.2 Browser Automation + AI Cognitive Architecture** -- Phases 1-10 (shipped 2026-03-04)
- **v0.3 Package Ecosystem + Stdlib Runtime** -- Phases 11-17 (shipped 2026-03-05)
- **v0.4 Security Intelligence Platform** -- Phases 18-46 (in progress)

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

**Milestone Goal:** Make Tallow the definitive language for security research, intelligence gathering, and privacy-preserving computation -- with every operation compiler-enforced for legality and privacy.

- [x] **Phase 18: Binary Hardening** - LLVM-level CFI, shadow stacks, canaries, W^X for attack-resistant binaries (completed 2026-03-06)
- [x] **Phase 19: Core Networking** - QUIC/HTTP3, DNS-over-HTTPS, JA3 fingerprint control, WebSocket, PacketCapture (completed 2026-03-06)
- [x] **Phase 20: OSINT Type System** - Target types, subdomain enumeration, tech fingerprinting, domain/email intel, document metadata (completed 2026-03-06)
- [x] **Phase 21: Privacy & Consent** - Differential privacy with epsilon tracking, consent types, jurisdiction enforcement, erasability, PIA generation (completed 2026-03-06)
- [x] **Phase 22: Intelligence Platform** - IntelGraph entity graph, IOC enrichment, WebArchive, port scanning, ScanDB, OPSEC profiles, intelligence reporting (completed 2026-03-06)
- [x] **Phase 23: Stealth & Advanced Networking** - Proxy chaining, WireGuard, packet capture, gRPC, mTLS identity, traffic shaping, censorship resistance (completed 2026-03-06)
- [x] **Phase 24: Supply Chain & Audit** - SBOM generation, reproducible builds, dependency signing, seccomp sandboxing, tamper-evident logs, data lineage (completed 2026-03-07)
- [x] **Phase 25: Security Compiler Passes** - Constant-time verification, contract programming, property-based testing, k-anonymity, synthetic data, AI Act compliance (completed 2026-03-07)
- [x] **Phase 26: Stdlib & Package Evolution** - Workspace support, hosted registry, legal propagation, interface files, script runner, fs.watch, io_uring, HTML parsing, ML-DSA, raw sockets (completed 2026-03-07)
- [x] **Phase 27: Language Evolution** - Self-hosting, async runtime, generics codegen, trait system, testing framework, cross-compilation, WebAssembly, macOS (completed 2026-03-07)
- [x] **Phase 28: Research Security** - ZK proof circuits, SGX/TDX enclaves, ARM MTE, CHERI capabilities, homomorphic encryption, MPC, mesh networking (completed 2026-03-07)
- [x] **Phase 29: Core Cryptography Suite** - PQC extended (SLH-DSA, FALCON, FrodoKEM, Classic McEliece), symmetric extensions (AEGIS, AES-GCM-SIV, XChaCha20), key infrastructure (HSM, HKDF, X.509, PASETO) (completed 2026-03-07)
- [x] **Phase 30: EU Regulatory Compliance Suite** - CRA SBOM mandate (CycloneDX/SPDX), NIS2 Art.21 crypto policy mapping, DORA ICT incident logging, BSI TR-02102 algorithm warnings, @cra_class annotation, tallow audit --cra/--nis2/--dora reports (completed 2026-03-17)
- [ ] **Phase 31: EU AI Act Agent Compliance** - @ai_system annotation (Art.9 risk mgmt, Art.12 logging, Art.13 transparency, Art.14 human oversight), @requires_human_approval gate, @explainable annotation, model provenance tracking, EU AI Act compliance report generation
- [ ] **Phase 32: Formal Contracts & Safety Levels** - requires/ensures/invariant contract syntax, @safety_critical(level: .asil_d|.sil_4|.dal_a), SMT verification condition export (Z3), runtime assertion injection, DO-178C/ISO 26262/IEC 61508 compliance modes
- [ ] **Phase 33: Advanced Crypto Protocols** - FROST threshold signatures (RFC 9591), OPAQUE password auth (RFC 9807), BBS+ anonymous credentials (W3C VC), Noise Framework pattern types, blind signatures (RFC 9474), SPAKE2 (RFC 9382)
- [ ] **Phase 34: Privacy Crypto & Primitives** - VRF (RFC 9381), Shamir/Feldman secret sharing, FF1/FF3-1 format-preserving encryption (.tokenize()), BLS signature aggregation, SLH-DSA conservative signing, OPRF, Double Ratchet for agent comms
- [ ] **Phase 35: Constant-Time IR & Verified Crypto** - LLVM __builtin_ct_select for secret ops, HACL* FFI bindings, IR-level timing verification, secret-dependent branch elimination, KyberSlash-class defense, compiler-guaranteed CT semantics
- [ ] **Phase 36: Supply Chain Integrity** - SBOM generation (SPDX 3.0/CycloneDX), CBOM (Cryptography Bill of Materials), Sigstore keyless signing, SLSA provenance, author key pinning, maintainer change alerts, tallow audit --supply-chain
- [ ] **Phase 37: SAST & Taint Analysis** - Untrusted<T> provenance types (Pegasus-class defense), SQLQuery parameterized type, Path jail type, @unsafe_shell annotation, interprocedural taint flow, SARIF output, CWE cross-references on error codes
- [ ] **Phase 38: Digital Forensics & STIX Types** - STIX 2.1 first-class types with compile-time schema validation, MITRE ATT&CK technique taxonomy, EvidenceChain type, forensic artifact parsing (EVTX/MFT/Prefetch/PCAP), timeline construction
- [ ] **Phase 39: Threat Hunting & Detection Engineering** - YARA-X integration, Sigma rule type system with multi-target emission (Splunk/Elastic/Sentinel), @detection annotation with ATT&CK mapping, detection-as-code CI/CD, detection coverage audit
- [ ] **Phase 40: Incident Response & SOAR** - Compiled playbook types, alert triage with context enrichment, IOC scanning, containment action types, STIX/TAXII feed ingestion, automated response with @agent_task boundaries
- [ ] **Phase 41: Observability & Telemetry** - @observable annotation with automatic OTel span/metric injection, OTLP/Prometheus export, SLI/SLO tracking with error budgets, anomaly detection hooks, eBPF-aware runtime visibility
- [ ] **Phase 42: Container & Cloud Security** - IaC type system with K8s RBAC validation, @sandboxed annotation with seccomp emission, container image hash verification, IAM policy types, eBPF security policy compilation target
- [ ] **Phase 43: Hardware Security & Identity** - TPM 2.0 attestation API, FIDO2/passkey stdlib, platform attestation in @legal, HSM/PKCS#11 key operations, ARM MTE runtime integration, secure boot chain verification
- [ ] **Phase 44: Safety-Critical & IoT** - SIL/ASIL safety types with bounded_by loops, @no_heap/@no_recursion annotations, MISRA-equivalent rule enforcement, ICS protocol types (Modbus/DNP3/OPC-UA), firmware signing, secure OTA
- [ ] **Phase 45: Quantum-Safe Infrastructure** - [crypto_policy] in tallow.toml (warn_classical/reject_classical/min_sym_bits), tallow crypto-inventory CLI, algorithm version in types SealedData<Algo>, hybrid X25519+ML-KEM as default, key rotation primitives
- [ ] **Phase 46: Privacy-Enhancing Computation** - Unified ZK/MPC/FHE framework with real crate integration, anon.MixChannel (Nym/mixnet), Rosenpass WireGuard PQ mode, ECH on TLSConn, MetaPrivate<T> metadata-private type, MLS group key for agent swarms

## Phase Details

### Phase 18: Binary Hardening
**Goal**: Compiled Tallow binaries resist exploitation through hardware and compiler-enforced memory safety mechanisms
**Depends on**: Nothing (first v0.4 phase, builds on existing LLVM codegen)
**Requirements**: HARDEN-01, HARDEN-02, HARDEN-03, HARDEN-04
**Success Criteria** (what must be TRUE):
  1. `tallow build --release` produces binaries with LLVM CFI metadata on all indirect call sites, verified via `llvm-objdump`
  2. Shadow stack protection is emitted for all functions, protecting return addresses from ROP attacks
  3. Stack canaries are present on all non-leaf functions (`-fstack-protector-strong` equivalent in emitted IR)
  4. No memory page in the emitted binary is simultaneously writable and executable (W^X verified via PE/ELF analysis)
**Plans**: 5 plans

Plans:
- [ ] 18-01-PLAN.md — IR hardening attributes, CET module flags, clang flags (HARDEN-01/02/03)
- [ ] 18-02-PLAN.md — Binary-level W^X verification integration tests (HARDEN-04)

### Phase 19: Core Networking
**Goal**: Users can make QUIC/HTTP3 connections, encrypt DNS, control TLS fingerprints, use WebSockets, and capture packets -- all as first-class language types
**Depends on**: Phase 18 (hardened binary foundation)
**Requirements**: NET-01, NET-02, NET-03, NET-04, NET-09
**Success Criteria** (what must be TRUE):
  1. `QuicStream.connect(url)` establishes QUIC/HTTP3 connections with 0-RTT support, returning typed responses
  2. `@dns_policy(.doh)` annotation causes all DNS lookups in annotated functions to go through DNS-over-HTTPS
  3. `@fingerprint(.chrome_120)` produces a TLS ClientHello matching Chrome 120's JA3/JA4 hash
  4. `WebSocket.connect(url)` sends and receives typed messages with automatic reconnection
**Plans**: 5 plans

Plans:
- [ ] 19-01-PLAN.md — QUIC/HTTP3, WebSocket, and PacketCapture struct types (NET-01, NET-04, NET-09)
- [ ] 19-02-PLAN.md — DNS-over-HTTPS and JA3/JA4 fingerprint annotations (NET-02, NET-03)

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
**Plans**: 5 plans

Plans:
- [x] 20-01-PLAN.md — Target types + provenance, subdomain enumeration, tech fingerprinting (OSINT-01, OSINT-02, OSINT-03) (completed 2026-03-06)
- [ ] 20-02-PLAN.md — Domain/email intel, document metadata extraction with privacy enforcement (OSINT-04, OSINT-05, OSINT-06)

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
**Plans**: 5 plans

Plans:
- [x] 21-01-PLAN.md — DP epsilon tracking, @purpose enforcement, add_noise primitives (PRIV-01, PRIV-02, PRIV-03, PRIV-04)
- [x] 21-02-PLAN.md — Consent<T> wrapper type, @jurisdiction enforcement (PRIV-05, PRIVX-01)
- [ ] 21-03-PLAN.md — @erasable copy tracking, purge verification, tallow pia CLI (PRIVX-02, PRIVX-05)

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
**Plans**: 6 plans

Plans:
- [ ] 22-01-PLAN.md -- IntelGraph with Admiralty codes and STIX 2.1 export
- [ ] 22-02-PLAN.md -- @opsec compiler pass for identity compartmentalization
- [ ] 22-03-PLAN.md -- IOC enrichment, WebArchive, and ScanDB integration
- [ ] 22-04-PLAN.md -- Scanner with ScanScope and IntelReport builder

### Phase 23: Stealth & Advanced Networking
**Goal**: Users can chain proxies, tunnel through WireGuard, capture packets, serve gRPC, shape traffic, and resist censorship -- with identity compartmentalization
**Depends on**: Phase 19 (core networking types)
**Requirements**: NET-05, NET-06, NET-07, NET-08, NET-10, NET-11, NET-12
**Success Criteria** (what must be TRUE):
  1. `ProxyChain([socks5, http, tor])` routes traffic through multi-hop chains with per-hop rotation
  2. `Tunnel.wireguard(endpoint, key)` creates first-class WireGuard VPN tunnel connections
  3. `PacketCapture.start(interface)` captures network packets as typed Tallow values with protocol dissection
  4. `@identity` annotation attaches SPIFFE identity to connections for mTLS/zero-trust verification
  5. `Transport.obfs4()` / `.meek()` / `.snowflake()` pluggable transports work for censorship resistance
**Plans**: 5 plans

Plans:
- [ ] 23-01-PLAN.md -- TorPool, ProxyChain, WireGuard tunnel types (NET-05, NET-06, NET-08)
- [ ] 23-02-PLAN.md -- @identity compiler pass + gRPC client/server (NET-07, NET-10)
- [ ] 23-03-PLAN.md -- TrafficShape + pluggable transports (NET-11, NET-12)

### Phase 24: Supply Chain & Audit
**Goal**: Tallow projects produce verifiable software supply chain artifacts, with tamper-evident audit trails and data lineage tracking
**Depends on**: Phase 18 (binary hardening), Phase 21 (privacy tracking for lineage)
**Requirements**: HARDEN-05, HARDEN-06, HARDEN-07, AUDIT-01, AUDIT-02, AUDIT-03
**Success Criteria** (what must be TRUE):
  1. `tallow sbom` generates CycloneDX or SPDX bill of materials listing all Rust crate and Tallow package dependencies
  2. Building the same source with the same tallow version produces byte-identical binary output
  3. Published packages carry Sigstore/cosign signatures with SLSA provenance attestation
  4. `@sandbox` annotation restricts a function's available syscalls via seccomp-bpf at runtime (Linux)
  5. Audit logs use hash-chained Merkle tree structure, and every data value carries a provenance chain tracking origin, transformations, and handlers
**Plans**: 5 plans

Plans:
- [ ] 24-01-PLAN.md -- SBOM generation and reproducible builds (HARDEN-05, HARDEN-06)
- [ ] 24-02-PLAN.md -- Package signing, SLSA provenance, and @sandbox pass (HARDEN-07, AUDIT-01)
- [ ] 24-03-PLAN.md -- Merkle audit logs and data lineage provenance (AUDIT-02, AUDIT-03)

### Phase 25: Security Compiler Passes
**Goal**: The compiler verifies constant-time cryptographic code, enforces function contracts, supports property-based testing, and provides anonymization and regulatory compliance primitives
**Depends on**: Phase 21 (privacy types), Phase 24 (audit infrastructure)
**Requirements**: SECPASS-01, SECPASS-02, SECPASS-03, PRIVX-03, PRIVX-04, PRIVX-06
**Success Criteria** (what must be TRUE):
  1. Constant-time compiler pass rejects cryptographic functions with secret-dependent branches or variable-time memory access patterns
  2. `@requires` / `@ensures` / `@invariant` annotations cause compile-time verification of function pre/post conditions
  3. `@property fn(x: i32) { assert(...) }` runs property-based tests via `tallow test` with random input generation
  4. `data.anonymize(k: 5)` generalizes/suppresses data until k-anonymous; `Dataset.synthesize(schema, n: 1000)` generates synthetic data with zero PII
  5. `@ai_risk_level(.high)` annotation classifies AI systems per EU AI Act requirements
**Plans**: 5 plans

Plans:
- [ ] 25-01: Constant-time verification pass
- [ ] 25-02: Contract programming and property-based testing
- [ ] 25-03: k-anonymity, synthetic data, and AI Act compliance

### Phase 26: Stdlib & Package Evolution
**Goal**: The standard library and package manager support workspaces, a hosted registry, filesystem watching, HTML parsing, ML-DSA signatures, raw sockets, and cross-package legal propagation
**Depends on**: Phase 24 (supply chain for package signing), Phase 19 (networking for registry)
**Requirements**: PKGX-01, PKGX-02, PKGX-03, PKGX-04, PKGX-05, STDX-01, STDX-02, STDX-03, STDX-04, STDX-05
**Success Criteria** (what must be TRUE):
  1. Workspace `tallow.toml` manages multiple packages with shared lockfile and inter-package dependencies
  2. `pkg.tallow-lang.org` serves packages for `tallow add`, `tallow publish`, and `tallow search`
  3. `@legal` requirements compose through transitive dependencies -- importing a package with `@legal(basis: .consent)` propagates that requirement to the consumer
  4. `fs.watch(path)` delivers filesystem change notifications; `html.parse(str).select(".class")` returns typed DOM nodes
  5. `net.listen()` creates raw TCP/UDP socket servers; ML-DSA post-quantum signatures work for generation and verification
**Plans**: 5 plans

Plans:
- [ ] 26-01: Workspace support and hosted registry server
- [ ] 26-02: Legal propagation and package interface files
- [ ] 26-03: Script runner and stdlib extensions (fs.watch, io_uring, HTML, ML-DSA, raw sockets)

### Phase 27: Language Evolution
**Goal**: The Tallow language gains async/await, generics in compiled code, a trait system, a real testing framework, cross-compilation, WebAssembly output, macOS support, and self-hosting
**Depends on**: Phase 18 (codegen hardening), Phase 26 (stdlib foundation)
**Requirements**: LANG-01, LANG-02, LANG-03, LANG-04, LANG-05, LANG-06, LANG-07, LANG-08
**Success Criteria** (what must be TRUE):
  1. `async fn` and `await` work with io_uring (Linux) or IOCP (Windows) backend for concurrent I/O
  2. Generic functions and structs compile to native code via LLVM monomorphization
  3. Trait definitions with `impl Trait for Type` enable polymorphism with compile-time dispatch
  4. `tallow test` discovers and runs `.tl` test files with assertions, setup/teardown, and coverage reporting
  5. `tallow build --target arm64-linux` cross-compiles, `tallow build --target wasm` emits WebAssembly, `tallow build` works on macOS, and the Tallow compiler can compile itself
**Plans**: 5 plans

Plans:
- [ ] 27-01-PLAN.md — Async runtime FFI codegen (LANG-05)
- [ ] 27-02-PLAN.md — Generics monomorphization + trait system (LANG-06, LANG-07)
- [ ] 27-03-PLAN.md — Testing framework: lifecycle, assertions, coverage (LANG-08)
- [ ] 27-04-PLAN.md — Cross-compilation, WASM, macOS targets (LANG-02, LANG-03, LANG-04)
- [ ] 27-05-PLAN.md — Self-hosting bootstrap subset compiler (LANG-01)

### Phase 28: Research Security
**Goal**: Tallow supports cutting-edge security primitives -- zero-knowledge proofs, trusted execution, hardware memory safety, homomorphic encryption, multi-party computation, and mesh networking
**Depends on**: Phase 25 (security compiler passes), Phase 23 (advanced networking)
**Requirements**: ADVSEC-01, ADVSEC-02, ADVSEC-03, ADVSEC-04, PRIVX-07, PRIVX-08, NET-13
**Success Criteria** (what must be TRUE):
  1. Annotated Tallow functions compile to ZK-SNARK/STARK circuits for zero-knowledge proof generation and verification
  2. `@enclave` annotation marks code for SGX/TDX trusted execution environments with attestation support
  3. ARM MTE integration detects use-after-free at hardware level; CHERI capability pointers enforce spatial/temporal memory safety
  4. `encrypted<T>` type enables computation on ciphertext without decryption; `@mpc` annotation enables secret sharing across N parties
  5. `MeshNode` type provides peer-to-peer overlay networking with gossip protocol and DHT
**Plans**: 4 plans

Plans:
- [ ] 28-01-PLAN.md — Zero-knowledge proof circuit compilation
- [ ] 28-02-PLAN.md — SGX/TDX enclaves and ARM MTE/CHERI capabilities
- [ ] 28-03-PLAN.md — Homomorphic encryption and secure multi-party computation
- [ ] 28-04-PLAN.md — Mesh networking with gossip and DHT

### Phase 29: Core Cryptography Suite
**Goal**: Tallow ships the most comprehensive cryptographic primitive library of any systems language -- every NIST-standardized PQC algorithm, nonce-misuse-resistant AEAD, hardware-accelerated ciphers, and full key infrastructure
**Depends on**: Phase 18 (binary hardening), Phase 26 (stdlib for crypto module hosting)
**Requirements**: PQC-01, PQC-02, PQC-03, PQC-04, PQC-05, KINF-01, KINF-02, KINF-03, KINF-04, KINF-05, SYM-01, SYM-02, SYM-03, SYM-04, SYM-05, SYM-06
**Success Criteria** (what must be TRUE):
  1. SLH-DSA, FALCON, FrodoKEM, and Classic McEliece all generate keys, sign/encapsulate, and verify/decapsulate with NIST KAT vectors passing
  2. `KeyExchange.hybrid(.ml_kem_768, .x25519)` produces a shared secret combining both PQC and classical algorithms
  3. AES-GCM-SIV, AEGIS-128L/256, and XChaCha20-Poly1305 encrypt/decrypt with test vectors, and AEGIS achieves >2x throughput vs AES-GCM on AES-NI hardware
  4. HKDF, AES-KW, KMAC, TupleHash, ParallelHash, SipHash, and Poly1305 all produce correct output per their respective RFCs/NIST specs
  5. `Hsm.connect(slot)` interfaces with PKCS#11 hardware; `Cert.generate()` creates X.509 certificates; `Paseto.v4_local()` produces valid PASETO tokens
**Plans**: 3 plans

Plans:
- [ ] 29-01: PQC extended algorithms (SLH-DSA, FALCON, FrodoKEM, Classic McEliece, hybrid KE)
- [ ] 29-02: Symmetric extensions (AES-GCM-SIV, AEGIS, XChaCha20, SHA-3 derived, SipHash, Poly1305)
- [ ] 29-03: Key infrastructure (HSM/PKCS#11, key wrapping, HKDF, X.509, PASETO)

### Phase 30: EU Regulatory Compliance Suite
**Goal**: Tallow enforces CRA, NIS2, and DORA compliance at compile time — SBOM generation, crypto policy mapping, incident logging, and algorithm warnings are built into the toolchain
**Depends on**: Phase 24 (supply chain/SBOM), Phase 29 (core crypto for algorithm inventory)
**Requirements**: CRA-01 through CRA-05, NIS2-01 through NIS2-03, DORA-01 through DORA-03
**Success Criteria** (what must be TRUE):
  1. `tallow audit --cra` generates CycloneDX/SPDX SBOM with vulnerability cross-references meeting CRA Annex I
  2. `@cra_class(level)` annotation classifies software products; class II triggers additional security requirements
  3. NIS2 Art.21 crypto policy mapping warns on non-compliant algorithm usage based on BSI TR-02102
  4. DORA ICT incident logging captures all required fields per Art.19 with automatic severity classification
  5. `tallow audit --nis2` and `tallow audit --dora` produce jurisdiction-specific compliance reports
**Plans**: 3 plans

Plans:
- [x] 30-01: CRA SBOM mandate (CycloneDX/SPDX generation, @cra_class annotation) (completed 2026-03-17)
- [x] 30-02: NIS2 crypto policy mapping and BSI TR-02102 algorithm warnings (completed 2026-03-17)
- [x] 30-03: DORA ICT incident logging, severity classification, and audit reports (completed 2026-03-17)

### Phase 31: EU AI Act Agent Compliance
**Goal**: AI systems built in Tallow satisfy EU AI Act requirements — risk management, logging, transparency, and human oversight are compile-time enforced via annotations
**Depends on**: Phase 30 (EU regulatory framework), Phase 9 (agent task system)
**Requirements**: AIAC-01 through AIAC-08
**Success Criteria** (what must be TRUE):
  1. `@ai_system(risk: .high, art9: true)` annotation triggers mandatory risk management documentation
  2. Art.12 logging captures all inference inputs/outputs with retention and tamper-evidence
  3. `@explainable` annotation requires decision explanation generation for Art.13 transparency
  4. `@requires_human_approval` gate blocks autonomous high-risk decisions per Art.14
  5. Model provenance tracking links training data → model → deployment with cryptographic attestation
**Plans**: 3 plans

Plans:
- [ ] 31-01: @ai_system annotation with risk classification and Art.9 risk management
- [ ] 31-02: Art.12 logging, Art.13 transparency (@explainable), Art.14 human oversight
- [ ] 31-03: Model provenance tracking and EU AI Act compliance report generation

### Phase 32: Formal Contracts & Safety Levels
**Goal**: Tallow supports requires/ensures/invariant contract syntax with SMT export and safety-critical annotations for DO-178C, ISO 26262, and IEC 61508
**Depends on**: Phase 25 (security compiler passes)
**Requirements**: FCON-01 through FCON-06, SAFE-01 through SAFE-04
**Success Criteria** (what must be TRUE):
  1. `requires(x > 0)` / `ensures(result >= 0)` / `invariant(self.count <= self.max)` syntax parses and validates
  2. `@safety_critical(level: .asil_d)` prevents calling lower-safety-level functions without explicit downgrade
  3. Contract violations emit Z3-compatible SMT-LIB2 verification conditions
  4. Runtime assertion injection is toggled by build profile (debug=on, release=configurable)
  5. Safety level lattice enforces DO-178C DAL-A through DAL-E ordering at compile time
**Plans**: 3 plans

Plans:
- [ ] 32-01-PLAN.md — @safety_critical annotation with unified safety level lattice (SAFE-01, SAFE-02, SAFE-03)
- [ ] 32-02-PLAN.md — SMT-LIB2 verification condition export and tallow smt-export CLI (FCON-05, FCON-06)
- [ ] 32-03-PLAN.md — Build-profile contract toggle and integration tests (FCON-01..04, SAFE-04)

### Phase 33: Advanced Crypto Protocols
**Goal**: Tallow supports FROST threshold signatures, OPAQUE password auth, BBS+ anonymous credentials, Noise Framework, blind signatures, and SPAKE2 as first-class primitives
**Depends on**: Phase 29 (core crypto primitives)
**Requirements**: TSIG-01, TSIG-02, CPROT-01, CPROT-03, CPROT-05, APRIM-05
**Success Criteria** (what must be TRUE):
  1. FROST t-of-n threshold signing produces valid Schnorr signatures per RFC 9591 with DKG
  2. OPAQUE registration/login never exposes password to server per RFC 9807
  3. BBS+ credentials allow selective attribute disclosure (prove age > 18 without revealing DOB)
  4. `NoiseSession.handshake(.XX)` completes Noise protocol handshake with encrypted channel establishment
  5. Blind signatures (RFC 9474) and SPAKE2 (RFC 9382) complete with standard test vectors
**Plans**: 3 plans

Plans:
- [ ] 33-01-PLAN.md — FROST threshold signatures, blind signatures (RFC 9474), SPAKE2 (RFC 9382) (TSIG-01, TSIG-02, CPROT-05)
- [ ] 33-02-PLAN.md — OPAQUE asymmetric PAKE (RFC 9807), BBS+ anonymous credentials (CPROT-03, APRIM-05)
- [ ] 33-03-PLAN.md — Noise Framework pattern types (XX/IK/NK) via snow crate (CPROT-01)

### Phase 34: Privacy Crypto & Primitives
**Goal**: VRF, secret sharing, format-preserving encryption, BLS aggregation, and Double Ratchet for agent communications
**Depends on**: Phase 29 (core crypto), Phase 33 (protocol building blocks)
**Requirements**: PCRYP-01 through PCRYP-07
**Success Criteria** (what must be TRUE):
  1. VRF (RFC 9381) proves and verifies pseudorandom output without revealing secret key
  2. Shamir/Feldman secret sharing splits secrets into t-of-n shares with verifiable commitments
  3. FF1/FF3-1 `.tokenize()` encrypts credit card numbers to valid credit card numbers (format-preserving)
  4. BLS signature aggregation combines N signatures into 1 with batch verification
  5. Double Ratchet maintains forward secrecy across agent message chains
**Plans**: 3 plans

Plans:
- [ ] 34-01: VRF (RFC 9381) and Shamir/Feldman secret sharing
- [ ] 34-02: FF1/FF3-1 format-preserving encryption and BLS signature aggregation
- [ ] 34-03: SLH-DSA conservative signing, OPRF, and Double Ratchet for agent comms

### Phase 35: Constant-Time IR & Verified Crypto
**Goal**: The compiler guarantees constant-time execution for secret-dependent operations and provides HACL* FFI bindings for verified crypto
**Depends on**: Phase 29 (crypto primitives), Phase 25 (security compiler passes)
**Requirements**: CTIR-01 through CTIR-05
**Success Criteria** (what must be TRUE):
  1. Secret-dependent branches are eliminated via `__builtin_ct_select` at LLVM IR level
  2. HACL* FFI bindings provide verified implementations of core crypto operations
  3. IR-level timing verification pass detects and rejects non-constant-time patterns on secret types
  4. KyberSlash-class division-on-secret attacks are caught at compile time
  5. `@constant_time` annotation enforces CT semantics with compiler guarantee
**Plans**: 3 plans

Plans:
- [ ] 35-01-PLAN.md — KyberSlash E1204 detection + IR timing verification helper (CTIR-03, CTIR-04, CTIR-05)
- [ ] 35-02-PLAN.md — HACL* FFI bindings with verified-equivalent crypto dispatch (CTIR-02)
- [ ] 35-03-PLAN.md — Codegen CT select branch elimination + optnone attribute (CTIR-01, CTIR-05)
### Phase 36: Supply Chain Integrity
**Goal**: Complete supply chain security with SBOM, CBOM, Sigstore signing, SLSA provenance, and maintainer trust verification
**Depends on**: Phase 24 (supply chain basics), Phase 30 (CRA SBOM mandate)
**Requirements**: SCI-01 through SCI-07
**Success Criteria** (what must be TRUE):
  1. `tallow sbom` generates SPDX 3.0 and CycloneDX 1.6 with full dependency graph
  2. CBOM (Cryptography Bill of Materials) inventories all crypto algorithms used in the binary
  3. Sigstore keyless signing produces verifiable build provenance without long-lived keys
  4. SLSA Level 3 provenance attestation accompanies every release build
  5. Author key pinning and maintainer change alerts detect supply chain compromise attempts
**Plans**: 3 plans

Plans:
- [ ] 36-01: SBOM generation (SPDX 3.0, CycloneDX 1.6) and CBOM crypto inventory
- [ ] 36-02: Sigstore keyless signing and SLSA provenance attestation
- [ ] 36-03: Author key pinning, maintainer trust, and tallow audit --supply-chain

### Phase 37: SAST & Taint Analysis
**Goal**: SQL injection, XSS, command injection, and path traversal are type errors — the compiler tracks untrusted data flow and rejects unsafe patterns
**Depends on**: Phase 25 (security compiler passes)
**Requirements**: SAST-01 through SAST-08
**Success Criteria** (what must be TRUE):
  1. `Untrusted<T>` values from user input cannot reach sinks without `@sanitizer` — violations are compile errors
  2. `SQLQuery` parameterized type prevents string concatenation into SQL (Pegasus-class defense)
  3. `Path` jail type prevents directory traversal at compile time
  4. `@unsafe_shell` annotation is required for any shell execution with taint propagation
  5. Interprocedural taint flow analysis with SARIF output and CWE cross-references
**Plans**: 3 plans

Plans:
- [ ] 37-01: Untrusted<T> provenance type and Source/Sink/Sanitizer framework
- [ ] 37-02: SQLQuery, Path jail, @unsafe_shell injection prevention passes
- [ ] 37-03: Interprocedural taint analysis, SARIF output, and CWE mapping

### Phase 38: Digital Forensics & STIX Types
**Goal**: STIX 2.1 first-class types, MITRE ATT&CK taxonomy, evidence chain primitives, and forensic artifact parsing
**Depends on**: Phase 24 (tamper-evident logging)
**Requirements**: FORS-01 through FORS-06
**Success Criteria** (what must be TRUE):
  1. STIX 2.1 types (Indicator, Malware, AttackPattern, etc.) with compile-time schema validation
  2. MITRE ATT&CK technique IDs are an enum type with tactic/technique/sub-technique hierarchy
  3. `EvidenceChain<T>` produces cryptographically linked records with hash verification
  4. Forensic artifact parsers handle EVTX, MFT, Prefetch, and PCAP formats as typed structs
  5. `Timeline.build(sources)` merges evidence sources into unified forensic timeline
**Plans**: 3 plans

Plans:
- [ ] 38-01-PLAN.md — STIX 2.1 SDO types, MITRE ATT&CK enum, EvidenceChain with BLAKE3 hash linking (FORS-01)
- [ ] 38-02-PLAN.md — Forensic artifact parsers: MemoryDump, DiskImage, FileCarver, NetworkCapture, VolatileData (FORS-02 through FORS-06)
- [ ] 38-03-PLAN.md — Timeline.build multi-source merge, stdlib/forensics.tl stubs, integration test fixture (FORS-01 through FORS-06)

### Phase 39: Threat Hunting & Detection Engineering
**Goal**: YARA-X integration, Sigma rule type system, detection-as-code CI/CD, and detection coverage auditing
**Depends on**: Phase 38 (STIX/ATT&CK types)
**Requirements**: THUNT-01 through THUNT-06
**Success Criteria** (what must be TRUE):
  1. `YaraRule.compile(source).scan(target)` integrates YARA-X as a language primitive
  2. `SigmaRule` type system validates rules at compile time with multi-target emission (Splunk/Elastic/Sentinel)
  3. `@detection` annotation maps rules to ATT&CK techniques with coverage tracking
  4. Detection-as-code CI/CD validates rule quality before deployment
  5. `tallow audit --detection-coverage` reports ATT&CK technique coverage gaps
**Plans**: 3 plans

Plans:
- [ ] 39-01: YARA-X integration and SigmaRule type system
- [ ] 39-02: @detection annotation with ATT&CK mapping and multi-target emission
- [ ] 39-03: Detection-as-code CI/CD and coverage audit reporting

### Phase 40: Incident Response & SOAR
**Goal**: Compiled SOAR playbooks, alert triage, IOC scanning, containment actions, and STIX/TAXII feed integration
**Depends on**: Phase 38 (STIX types), Phase 39 (detection rules)
**Requirements**: IR-01 through IR-06
**Success Criteria** (what must be TRUE):
  1. `Playbook.compile(steps)` produces verified executables from SOAR-style playbooks with rollback
  2. Alert triage enriches alerts with context from threat intelligence feeds
  3. `IOCScanner.scan(host, indicators)` scans for compromise indicators across filesystem/registry/network
  4. Containment action types enforce @agent_task permission boundaries for automated response
  5. STIX/TAXII feed ingestion populates typed threat intelligence for correlation
**Plans**: 3 plans

Plans:
- [ ] 40-01: Compiled SOAR playbooks and alert triage with context enrichment
- [ ] 40-02: IOC scanning, containment actions, and automated response boundaries
- [ ] 40-03: STIX/TAXII feed ingestion and threat intelligence correlation

### Phase 41: Observability & Telemetry
**Goal**: @observable annotation with automatic OTel instrumentation, OTLP/Prometheus export, SLI/SLO tracking, and eBPF-aware runtime visibility
**Depends on**: Phase 21 (privacy types for field redaction)
**Requirements**: OTEL-01 through OTEL-06
**Success Criteria** (what must be TRUE):
  1. `@observable` annotation automatically injects OTel span start/end and metric recording
  2. OTLP and Prometheus export with batching, retry, and privacy-aware field redaction
  3. `SLI.define()` / `SLO.track()` calculate error budgets with burn-rate alerting
  4. Anomaly detection hooks trigger on statistical deviation from baselines
  5. eBPF-aware runtime emits kernel-level visibility events alongside application traces
**Plans**: 3 plans

Plans:
- [ ] 41-01: @observable annotation with automatic OTel span/metric injection
- [ ] 41-02: OTLP/Prometheus export, privacy-aware redaction, and trace sampling
- [ ] 41-03: SLI/SLO tracking, anomaly detection, and eBPF runtime visibility

### Phase 42: Container & Cloud Security
**Goal**: IaC type system, @sandboxed annotation with seccomp emission, container verification, IAM policy types, and eBPF security compilation
**Depends on**: Phase 36 (supply chain for image verification)
**Requirements**: CLOUD-01 through CLOUD-06
**Success Criteria** (what must be TRUE):
  1. IaC type system validates K8s RBAC policies at compile time
  2. `@sandboxed` annotation emits seccomp BPF profiles restricting syscalls
  3. Container image hash verification ensures only attested images deploy
  4. IAM policy types detect privilege escalation paths at compile time
  5. eBPF security policies compile from Tallow source to kernel bytecode
**Plans**: 3 plans

Plans:
- [ ] 42-01: IaC type system with K8s RBAC validation and IAM policy types
- [ ] 42-02: @sandboxed annotation with seccomp BPF emission
- [ ] 42-03: Container image verification and eBPF security policy compilation

### Phase 43: Hardware Security & Identity
**Goal**: TPM 2.0, FIDO2/passkey, HSM/PKCS#11, ARM MTE, and platform attestation in @legal annotations
**Depends on**: Phase 29 (crypto for key operations)
**Requirements**: HWSEC-01 through HWSEC-06
**Success Criteria** (what must be TRUE):
  1. TPM 2.0 attestation API with PCR quoting and sealed storage
  2. FIDO2/passkey stdlib handles WebAuthn registration and authentication flows
  3. Platform attestation can be referenced in `@legal` annotations for trust anchoring
  4. HSM/PKCS#11 key operations with slot enumeration and key lifecycle management
  5. ARM MTE runtime integration with tag-based memory safety enforcement
**Plans**: 3 plans

Plans:
- [ ] 43-01: TPM 2.0 attestation API and FIDO2/passkey stdlib
- [ ] 43-02: HSM/PKCS#11 key operations and platform attestation in @legal
- [ ] 43-03: ARM MTE runtime integration and secure boot chain verification

### Phase 44: Safety-Critical & IoT
**Goal**: SIL/ASIL safety types, @no_heap/@no_recursion annotations, MISRA-equivalent rules, ICS protocol types, and firmware signing
**Depends on**: Phase 32 (formal contracts), Phase 43 (hardware security)
**Requirements**: SAFETY-01 through SAFETY-06, IOT-01 through IOT-04
**Success Criteria** (what must be TRUE):
  1. `bounded_by(N)` loop annotation prevents unbounded iteration in safety-critical paths
  2. `@no_heap` / `@no_recursion` annotations enforce stack-only memory and no recursive calls
  3. MISRA-equivalent rule set flags unsafe patterns as compile warnings/errors
  4. ICS protocol types (Modbus, DNP3, OPC-UA) with message validation
  5. Firmware signing and secure OTA with anti-rollback and delta updates
**Plans**: 3 plans

Plans:
- [ ] 44-01-PLAN.md — Safety compiler pass: SIL/ASIL lattice, @no_heap, @no_recursion, @bounded_by, MISRA rules (SAFETY-01, SAFETY-02)
- [ ] 44-02-PLAN.md — Safety runtime types + ICS protocols: Redundancy, Watchdog, StateMachine, FailSafe, Modbus, DNP3, OPC-UA (SAFETY-03, SAFETY-04, SAFETY-05, SAFETY-06)
- [ ] 44-03-PLAN.md — IoT security: FirmwareSigner, SecureOta, DeviceIdentity, LightweightCrypto (IOT-01, IOT-02, IOT-03, IOT-04)

### Phase 45: Quantum-Safe Infrastructure
**Goal**: Crypto policy in tallow.toml, crypto-inventory CLI, algorithm-versioned types, and key rotation primitives
**Depends on**: Phase 29 (core crypto), Phase 36 (supply chain/CBOM)
**Requirements**: QSAFE-01 through QSAFE-05
**Success Criteria** (what must be TRUE):
  1. `[crypto_policy]` in tallow.toml with warn_classical / reject_classical / min_sym_bits modes
  2. `tallow crypto-inventory` CLI lists all algorithms used with quantum-safety status
  3. `SealedData<Algo>` carries algorithm version for future-proof deserialization
  4. Hybrid X25519+ML-KEM is default key exchange with configurable fallback
  5. Key rotation primitives support automated re-encryption of long-lived data
**Plans**: 3 plans

Plans:
- [ ] 45-01: [crypto_policy] in tallow.toml and tallow crypto-inventory CLI
- [ ] 45-02: SealedData<Algo> algorithm-versioned types and hybrid default
- [ ] 45-03: Key rotation primitives and harvest-now-decrypt-later protection

### Phase 46: Privacy-Enhancing Computation
**Goal**: Unified ZK/MPC/FHE framework, anonymous communication channels, PQ WireGuard, ECH on TLS, MetaPrivate<T>, and MLS group key for agent swarms
**Depends on**: Phase 28 (research security for ZK/MPC/FHE), Phase 34 (privacy crypto)
**Requirements**: PEC-01 through PEC-06
**Success Criteria** (what must be TRUE):
  1. Unified ZK/MPC/FHE framework integrates real crate backends for each primitive
  2. `anon.MixChannel` provides Nym/mixnet-style anonymous communication
  3. Rosenpass WireGuard PQ mode and ECH on TLSConn for metadata privacy
  4. `MetaPrivate<T>` prevents metadata leakage (timing, size, access patterns)
  5. MLS group key management for multi-agent swarm encryption
**Plans**: 3 plans

Plans:
- [ ] 46-01-PLAN.md — Unified PEC namespace dispatch + MetaPrivate<T> compiler pass (PEC-01, PEC-04)
- [ ] 46-02-PLAN.md — anon.MixChannel, Rosenpass PQ WireGuard, ECH on TLSConn (PEC-02, PEC-03)
- [ ] 46-03-PLAN.md — MLS group key management + stdlib/pec.tl API stubs (PEC-05, PEC-06)

## Progress

**Execution Order:**
Phases execute in numeric order: 18 -> 19 -> 20 -> ... -> 46

| Phase | Milestone | Plans Complete | Status | Completed |
|-------|-----------|----------------|--------|-----------|
| 1-10 | v0.2 | 33/33 | Complete | 2026-03-04 |
| 11-17 | v0.3 | 19/19 | Complete | 2026-03-05 |
| 18. Binary Hardening | 2/2 | Complete    | 2026-03-06 | - |
| 19. Core Networking | 2/2 | Complete    | 2026-03-06 | - |
| 20. OSINT Type System | 2/2 | Complete   | 2026-03-06 | - |
| 21. Privacy & Consent | 3/3 | Complete    | 2026-03-06 | - |
| 22. Intelligence Platform | 4/4 | Complete    | 2026-03-06 | - |
| 23. Stealth & Advanced Networking | 3/3 | Complete    | 2026-03-06 | - |
| 24. Supply Chain & Audit | 3/3 | Complete    | 2026-03-07 | - |
| 25. Security Compiler Passes | 3/3 | Complete    | 2026-03-07 | - |
| 26. Stdlib & Package Evolution | 3/3 | Complete    | 2026-03-07 | - |
| 27. Language Evolution | 5/5 | Complete    | 2026-03-07 | - |
| 28. Research Security | 4/4 | Complete    | 2026-03-07 | - |
| 29. Core Cryptography Suite | 3/3 | Complete    | 2026-03-07 | - |
| 30. Advanced Signatures & Protocols | 3/3 | Complete    | 2026-03-17 | - |
| 31. Privacy Cryptography & Advanced Primitives | 1/3 | In Progress|  | - |
| 32. Digital Forensics | v0.4 | 0/4 | Not started | - |
| 33. Incident Response | v0.4 | 0/4 | Not started | - |
| 34. Malware Analysis & RE | v0.4 | 0/4 | Not started | - |
| 35. Threat Hunting | v0.4 | 0/3 | Not started | - |
| 36. SAST & Taint Analysis | v0.4 | 0/4 | Not started | - |
| 37. Container & Cloud Security | v0.4 | 0/4 | Not started | - |
| 38. DevSecOps & API Security | v0.4 | 0/4 | Not started | - |
| 39. Observability & Telemetry | v0.4 | 0/3 | Not started | - |
| 40. AI/ML Security | v0.4 | 0/4 | Not started | - |
| 41. Hardware Security | v0.4 | 0/4 | Not started | - |
| 42. Safety-Critical & IoT | v0.4 | 0/4 | Not started | - |
| 43. Quantum-Safe Infrastructure | v0.4 | 0/3 | Not started | - |
| 44. Regulatory Compliance | v0.4 | 0/4 | Not started | - |
| 45. Data Governance & Evidence | v0.4 | 0/4 | Not started | - |
| 46. Legal Tech & AI Ethics | v0.4 | 0/4 | Not started | - |

### Phase 47: Codegen Parity

**Goal**: Close the codegen gap from 32% to 90%+ — while/for loops, string/array/map methods, enum data variants, imports, and stdlib codegen for all 13 missing modules. Self_host.tl compiles via `tallow build`, compiled binaries pass same tests as interpreter.
**Depends on**: Phase 27 (language evolution), Phase 46 (final v0.4 phase)
**Requirements**: CGEN-01, CGEN-02, CGEN-03, CGEN-04, CGEN-05, CGEN-06, CGEN-07, CGEN-08
**Success Criteria** (what must be TRUE):
  1. `while` and `for` loops compile to LLVM IR with correct branch/phi patterns
  2. String methods (split, contains, trim, replace, starts_with + 25 more) work in compiled binaries
  3. Array methods (map, filter, fold, each, sort, zip + 35 more) work in compiled binaries
  4. Enum data variants, range types, and map methods compile correctly
  5. Multi-file imports work in codegen (`import module` resolves and links)
  6. Stdlib modules regex, process, rand, log, url, compress compile via FFI
  7. Stdlib modules crypto, http, net, db compile via FFI
  8. `tallow build examples/self_host.tl` produces a working binary that can compile hello_simple.tl
**Plans**: 6 plans

Plans:
- [x] 47-01-PLAN.md — Core method codegen: 12 string + 4 Result + 20 array methods
- [x] 47-02-PLAN.md — Enum data variants (tagged unions) + map methods (10+)
- [x] 47-03-PLAN.md — Import system (single-unit compilation) + stdlib tier 1 (rand, log, process, url)
- [x] 47-04-PLAN.md — Stdlib tier 2 stubs (crypto, http, net, db, compress, regex) + parity test
- [ ] 47-05-PLAN.md — Gap closure: 8 missing array methods + real regex/compress FFI
- [ ] 47-06-PLAN.md — Gap closure: self_host.tl compilation + parity verification


### Phase 48: Build TallowSync Tauri v2 desktop app

**Goal:** Cross-platform desktop GUI wrapping tallow's 24 transfer/sync/crypto CLI commands into a polished file manager with dual-panel navigation, real-time progress streaming, encryption dialogs, and system tray daemon mode
**Depends on:** Phase 47
**Requirements**: TSYNC-01 through TSYNC-12
**Success Criteria** (what must be TRUE):
  1. `cargo tauri dev` launches a frameless desktop window with React 19 + shadcn/ui frontend
  2. Rust backend depends on tallow lib crate and wraps transfer/crypto functions as typed IPC commands
  3. Dual resizable file panels browse real directories with breadcrumb navigation
  4. File copy/sync operations show real-time progress via Tauri Channel streaming
  5. Encrypt/decrypt dialogs wrap tallow vault functions with password input
  6. System tray icon with hide-to-tray on close and Show/Pause/Quit menu
**Plans**: 6 plans

Plans:
- [ ] 48-01-PLAN.md — Project scaffolding: Tauri v2 + React 19 + Vite + shadcn/ui + tallow path dependency
- [ ] 48-02-PLAN.md — Rust IPC commands: filesystem, copy, sync, crypto, system with tauri-specta bindings
- [ ] 48-03-PLAN.md — Frontend core UI: TitleBar, Sidebar, dual FilePanel, StatusBar, Zustand store
- [ ] 48-04-PLAN.md — Transfer operations: TanStack Query hooks, progress streaming, TransferQueue, dialogs
- [ ] 48-05-PLAN.md — System tray daemon, settings dialog, keyboard shortcuts
- [ ] 48-06-PLAN.md — Integration pass + end-to-end verification

### Phase 49: Full TallowSync UI redesign — Ive 2026 philosophy, destinations-not-modes, OKLCH cyan teal, Arc personality, all 24 commands

**Goal:** Transform TallowSync from traditional dual-pane file manager into Ive 2026 destinations-not-modes app with Arc Browser personality, OKLCH cyan teal accent system, drag-to-destination interaction, command palette, and all 24 CLI commands mapped to UI
**Requirements:** [TSUI-01, TSUI-02, TSUI-03, TSUI-04, TSUI-05, TSUI-06, TSUI-07, TSUI-08, TSUI-09, TSUI-10]
**Depends on:** Phase 48
**Plans:** 1/7 plans executed

Plans:
- [ ] 49-01-PLAN.md -- OKLCH color system, deps, types, ThemeProvider, NoiseTexture
- [ ] 49-02-PLAN.md -- IconRail + DestinationSidebar navigation
- [ ] 49-03-PLAN.md -- App shell restructure, native chrome, Inter font
- [ ] 49-04-PLAN.md -- DnD infrastructure, FilePanel compact redesign
- [ ] 49-05-PLAN.md -- Command palette, context menu, sounds, keyboard shortcuts
- [ ] 49-06-PLAN.md -- Floating transfer overlay, conflict diff panel
- [ ] 49-07-PLAN.md -- Integration, onboarding tour, settings, visual polish, verification
