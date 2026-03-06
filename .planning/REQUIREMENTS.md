# Requirements: Nixe v0.4 -- Security Intelligence Platform

**Defined:** 2026-03-05
**Core Value:** Privacy, legal compliance, and AI safety enforced at compile time -- not bolted on after.

## v0.4 Requirements

Requirements for v0.4 release. 74 features across 10 domains. Each maps to roadmap phases.

### Binary Hardening (HARDEN)

- [ ] **HARDEN-01**: Compiled binaries emit LLVM CFI metadata (`!type` + `llvm.type.test`) for forward-edge control flow integrity on all indirect calls
- [ ] **HARDEN-02**: Shadow stack support via LLVM `-fsanitize=shadow-call-stack` or Intel CET for backward-edge CFI (return address protection)
- [ ] **HARDEN-03**: Stack canaries enabled via `-fstack-protector-strong` LLVM attribute on all functions
- [ ] **HARDEN-04**: W^X enforcement -- emitted code never marks memory pages as both writable and executable
- [ ] **HARDEN-05**: `nixe sbom` generates CycloneDX or SPDX bill of materials listing all Rust crate dependencies and Nixe package dependencies
- [ ] **HARDEN-06**: Reproducible builds -- same source + same nixe version produces byte-identical binary output
- [ ] **HARDEN-07**: Package signatures via Sigstore/cosign with SLSA provenance attestation on published packages

### Supply Chain & Audit (AUDIT)

- [ ] **AUDIT-01**: seccomp-bpf sandboxing via `@sandbox` annotation limiting syscalls per function (Linux only)
- [ ] **AUDIT-02**: Tamper-evident logging -- hash-chained (Merkle tree) append-only audit logs with cryptographic integrity verification
- [ ] **AUDIT-03**: Data lineage tracking -- every value carries provenance chain (origin, transformations, handlers)

### Security Compiler Passes (SECPASS)

- [ ] **SECPASS-01**: Constant-time compiler pass verifies cryptographic code has no secret-dependent branches or memory access patterns
- [ ] **SECPASS-02**: Contract programming -- `@requires` / `@ensures` / `@invariant` pre/post conditions checked at compile time
- [ ] **SECPASS-03**: Property-based testing -- `@property fn(x: i32) { assert(...) }` integrated into `nixe test`

### Advanced Security (ADVSEC)

- [ ] **ADVSEC-01**: Zero-knowledge proof circuit compilation from annotated Nixe functions (ZK-SNARK/STARK)
- [ ] **ADVSEC-02**: `@enclave` annotation for SGX/TDX trusted execution environment awareness
- [ ] **ADVSEC-03**: ARM MTE (Memory Tagging Extension) integration for hardware use-after-free detection
- [ ] **ADVSEC-04**: CHERI capability hardware pointer support for spatial/temporal memory safety

### Differential Privacy (PRIV)

- [ ] **PRIV-01**: `@epsilon(value)` annotation tracks differential privacy budget per function
- [ ] **PRIV-02**: Laplace and Gaussian noise mechanisms as built-in primitives (`data.add_noise(epsilon: 0.1)`)
- [ ] **PRIV-03**: Privacy budget accounting across function composition tracked at compile time -- compiler warns when budget approaches limit
- [ ] **PRIV-04**: Data minimization enforcement -- `@purpose("analytics")` annotation blocks using data beyond declared purpose
- [ ] **PRIV-05**: `Consent<T>` wrapper type -- data is unusable without valid consent chain, consent withdrawal propagation

### Privacy Enhancement (PRIVX)

- [ ] **PRIVX-01**: `@jurisdiction(.eu)` on types -- cross-border data transfer is a compile error without adequacy decision
- [ ] **PRIVX-02**: `@erasable` type qualifier -- compiler tracks all copies, `purge(user_id)` guarantees deletion across all storage
- [ ] **PRIVX-03**: k-anonymity primitives -- `data.anonymize(k: 5)` generalizes/suppresses until k-anonymous
- [ ] **PRIVX-04**: Synthetic data generation -- `Dataset.synthesize(schema, n: 1000)` produces statistically similar data with zero PII
- [ ] **PRIVX-05**: `nixe pia` auto-generates Privacy Impact Assessment from code analysis
- [ ] **PRIVX-06**: `@ai_risk_level(.high)` annotation for EU AI Act system classification and compliance
- [ ] **PRIVX-07**: Homomorphic encryption -- `encrypted<T>` type for computation on ciphertext without decryption
- [ ] **PRIVX-08**: Secure multi-party computation -- `@mpc` annotation for secret sharing across N parties

### Networking (NET)

- [ ] **NET-01**: `QuicStream` first-class type with QUIC/HTTP3 support and 0-RTT connection establishment
- [ ] **NET-02**: `@dns_policy(.doh)` annotation -- all DNS queries encrypted via DNS-over-HTTPS by default
- [ ] **NET-03**: `@fingerprint(.chrome_120)` -- JA3/JA4 TLS client hello fingerprint mimicry controlled by annotation
- [ ] **NET-04**: `WebSocket.connect(url)` with typed message sending/receiving as a language primitive
- [ ] **NET-05**: `TorPool` type (like IPPool but onion-routed) with circuit management and `OnionAddr` type for hidden services
- [ ] **NET-06**: `ProxyChain([socks5, http, tor])` -- multi-hop proxy chaining with per-hop rotation
- [ ] **NET-07**: `@identity` annotation for mTLS/zero-trust -- every connection has SPIFFE identity
- [ ] **NET-08**: `Tunnel.wireguard(endpoint, key)` as first-class type for WireGuard VPN tunnels
- [ ] **NET-09**: `PacketCapture.start(interface)` -- pcap network capture as a language primitive
- [ ] **NET-10**: gRPC client/server support with protobuf code generation
- [ ] **NET-11**: `TrafficShape` type -- padding, constant-rate transmission, cover traffic for traffic analysis resistance
- [ ] **NET-12**: `Transport.obfs4()` / `.meek()` / `.snowflake()` -- pluggable transports for censorship resistance
- [ ] **NET-13**: `MeshNode` type -- peer-to-peer overlay networking with gossip protocol and DHT

### OSINT Primitives (OSINT)

- [ ] **OSINT-01**: `Target.domain()` / `.ip()` / `.email()` / `.org()` -- typed intelligence seed with provenance tracking
- [ ] **OSINT-02**: `target.enumerate_subdomains(sources: [.ct_logs, .dns_brute])` -- multi-source subdomain enumeration
- [ ] **OSINT-03**: `TechStack.detect(url)` -- Wappalyzer-equivalent technology fingerprinting with typed results
- [ ] **OSINT-04**: `DomainIntel.whois()`, `.dns_history()`, `ASNIntel.lookup()` -- typed domain/IP/ASN intelligence
- [ ] **OSINT-05**: `EmailIntel.breach_check()`, `.check_spf()`, `.check_dmarc()` -- email intelligence with privacy-safe breach checking (count only, no passwords)
- [ ] **OSINT-06**: `bytes.parse_document().metadata` -- PDF/Office metadata extraction and image EXIF/GPS extraction with private type enforcement
- [ ] **OSINT-07**: `IntelGraph` -- first-class typed entity graph with Admiralty confidence codes, typed nodes/edges, STIX 2.1 export
- [ ] **OSINT-08**: `ioc.enrich(sources: [.virustotal, .abuseipdb, .shodan])` -- unified IOC enrichment across threat intelligence APIs
- [ ] **OSINT-09**: `WebArchive.snapshots(url)` / `.diff()` -- Wayback Machine integration for temporal web intelligence
- [ ] **OSINT-10**: `Scanner.syn_scan(range, ports)` with `ScanScope` compile-time enforcement -- cannot scan outside authorized range
- [ ] **OSINT-11**: `ScanDB.query(filter)` -- unified Shodan/Censys/FOFA interface with typed `ScanRecord` results
- [ ] **OSINT-12**: `@opsec(profile: name)` -- compiler-enforced identity compartmentalization preventing cross-profile resource sharing
- [ ] **OSINT-13**: `IntelReport.build {}` -- typed intelligence reports with Admiralty codes, confidence scoring, multi-format export (STIX/PDF/HTML)

### Package Manager Extended (PKGX)

- [ ] **PKGX-01**: Workspace support with shared lockfile and inter-package dependencies in monorepo layout
- [ ] **PKGX-02**: Hosted package registry server (`pkg.nixe-lang.org`) with package publishing, search, and download
- [ ] **PKGX-03**: `@legal` propagation through transitive dependency tree -- legal basis requirements compose across packages
- [ ] **PKGX-04**: Package interface files (`.nxi`) for cross-package type checking without source code
- [ ] **PKGX-05**: Script runner with inline dependency declarations (`nixe run --script`)

### Stdlib Extended (STDX)

- [ ] **STDX-01**: `fs.watch(path)` for filesystem change notifications with callback
- [ ] **STDX-02**: io_uring backend for async filesystem I/O (Linux only)
- [ ] **STDX-03**: `html.parse(str)` with CSS selector queries returning typed DOM nodes
- [ ] **STDX-04**: ML-DSA post-quantum digital signature generation and verification
- [ ] **STDX-05**: `net.listen()` raw TCP/UDP socket server with connection handling

### Language Evolution (LANG)

- [ ] **LANG-01**: Self-hosting -- Nixe compiler written in Nixe (bootstrap from Rust compiler)
- [ ] **LANG-02**: Cross-compilation -- `nixe build --target arm64-linux` from any host platform
- [ ] **LANG-03**: WebAssembly target -- `nixe build --target wasm` for browser and WASI environments
- [ ] **LANG-04**: macOS support -- native ARM64 (Apple Silicon) and x86-64 binary generation
- [ ] **LANG-05**: Async runtime -- `async/await` with io_uring (Linux) or IOCP (Windows) backend
- [ ] **LANG-06**: Generics in codegen -- LLVM monomorphization for generic function/struct compilation
- [ ] **LANG-07**: Trait system -- interfaces/protocols for polymorphism with compile-time dispatch
- [ ] **LANG-08**: Testing framework -- `nixe test` runs `.nx` test files with assertions, setup/teardown, and coverage

## v0.5 Requirements (Deferred)

None -- all features included in v0.4.

## Out of Scope

| Feature | Reason |
|---------|--------|
| GPU/TPU offload stdlib | Phase 3 of original roadmap (years 2-5) |
| Mobile compilation (iOS/Android) | Phase 3 per original roadmap |
| Formal verification (Lean 4) | Phase 2 (2028-2032), research-phase item |
| Mechanistic interpretability | Phase 3 (2032-2038), too speculative |
| Browser runtime (Nixe in browser) | Phase 3 per original roadmap |
| DPDK kernel bypass | Needs dedicated hardware testing, deferred |
| Embedded LLM inference (llama.cpp) | Ollama HTTP is current approach |

## Traceability

| Requirement | Phase | Status |
|-------------|-------|--------|
| HARDEN-01 | Phase 18 | Pending |
| HARDEN-02 | Phase 18 | Pending |
| HARDEN-03 | Phase 18 | Pending |
| HARDEN-04 | Phase 18 | Pending |
| HARDEN-05 | Phase 24 | Pending |
| HARDEN-06 | Phase 24 | Pending |
| HARDEN-07 | Phase 24 | Pending |
| AUDIT-01 | Phase 24 | Pending |
| AUDIT-02 | Phase 24 | Pending |
| AUDIT-03 | Phase 24 | Pending |
| SECPASS-01 | Phase 25 | Pending |
| SECPASS-02 | Phase 25 | Pending |
| SECPASS-03 | Phase 25 | Pending |
| ADVSEC-01 | Phase 28 | Pending |
| ADVSEC-02 | Phase 28 | Pending |
| ADVSEC-03 | Phase 28 | Pending |
| ADVSEC-04 | Phase 28 | Pending |
| PRIV-01 | Phase 21 | Pending |
| PRIV-02 | Phase 21 | Pending |
| PRIV-03 | Phase 21 | Pending |
| PRIV-04 | Phase 21 | Pending |
| PRIV-05 | Phase 21 | Pending |
| PRIVX-01 | Phase 21 | Pending |
| PRIVX-02 | Phase 21 | Pending |
| PRIVX-03 | Phase 25 | Pending |
| PRIVX-04 | Phase 25 | Pending |
| PRIVX-05 | Phase 21 | Pending |
| PRIVX-06 | Phase 25 | Pending |
| PRIVX-07 | Phase 28 | Pending |
| PRIVX-08 | Phase 28 | Pending |
| NET-01 | Phase 19 | Pending |
| NET-02 | Phase 19 | Pending |
| NET-03 | Phase 19 | Pending |
| NET-04 | Phase 19 | Pending |
| NET-05 | Phase 23 | Pending |
| NET-06 | Phase 23 | Pending |
| NET-07 | Phase 23 | Pending |
| NET-08 | Phase 23 | Pending |
| NET-09 | Phase 19 | Pending |
| NET-10 | Phase 23 | Pending |
| NET-11 | Phase 23 | Pending |
| NET-12 | Phase 23 | Pending |
| NET-13 | Phase 28 | Pending |
| OSINT-01 | Phase 20 | Pending |
| OSINT-02 | Phase 20 | Pending |
| OSINT-03 | Phase 20 | Pending |
| OSINT-04 | Phase 20 | Pending |
| OSINT-05 | Phase 20 | Pending |
| OSINT-06 | Phase 20 | Pending |
| OSINT-07 | Phase 22 | Pending |
| OSINT-08 | Phase 22 | Pending |
| OSINT-09 | Phase 22 | Pending |
| OSINT-10 | Phase 22 | Pending |
| OSINT-11 | Phase 22 | Pending |
| OSINT-12 | Phase 22 | Pending |
| OSINT-13 | Phase 22 | Pending |
| PKGX-01 | Phase 26 | Pending |
| PKGX-02 | Phase 26 | Pending |
| PKGX-03 | Phase 26 | Pending |
| PKGX-04 | Phase 26 | Pending |
| PKGX-05 | Phase 26 | Pending |
| STDX-01 | Phase 26 | Pending |
| STDX-02 | Phase 26 | Pending |
| STDX-03 | Phase 26 | Pending |
| STDX-04 | Phase 26 | Pending |
| STDX-05 | Phase 26 | Pending |
| LANG-01 | Phase 27 | Pending |
| LANG-02 | Phase 27 | Pending |
| LANG-03 | Phase 27 | Pending |
| LANG-04 | Phase 27 | Pending |
| LANG-05 | Phase 27 | Pending |
| LANG-06 | Phase 27 | Pending |
| LANG-07 | Phase 27 | Pending |
| LANG-08 | Phase 27 | Pending |

**Coverage:**
- v0.4 requirements: 74 total
- Mapped to phases: 74
- Unmapped: 0

---
*Requirements defined: 2026-03-05*
*Last updated: 2026-03-05 -- roadmap traceability complete*
