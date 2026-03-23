# Requirements: Tallow v0.4 -- Security Intelligence Platform

**Defined:** 2026-03-05
**Core Value:** Privacy, legal compliance, and AI safety enforced at compile time -- not bolted on after.

## v0.4 Requirements

Requirements for v0.4 release. 325 features across 37 domains. Each maps to roadmap phases.

### Binary Hardening (HARDEN)

- [x] **HARDEN-01**: Compiled binaries emit LLVM CFI metadata (`!type` + `llvm.type.test`) for forward-edge control flow integrity on all indirect calls
- [x] **HARDEN-02**: Shadow stack support via LLVM `-fsanitize=shadow-call-stack` or Intel CET for backward-edge CFI (return address protection)
- [x] **HARDEN-03**: Stack canaries enabled via `-fstack-protector-strong` LLVM attribute on all functions
- [x] **HARDEN-04**: W^X enforcement -- emitted code never marks memory pages as both writable and executable
- [x] **HARDEN-05**: `tallow sbom` generates CycloneDX or SPDX bill of materials listing all Rust crate dependencies and Tallow package dependencies
- [x] **HARDEN-06**: Reproducible builds -- same source + same tallow version produces byte-identical binary output
- [x] **HARDEN-07**: Package signatures via Sigstore/cosign with SLSA provenance attestation on published packages

### Supply Chain & Audit (AUDIT)

- [x] **AUDIT-01**: seccomp-bpf sandboxing via `@sandbox` annotation limiting syscalls per function (Linux only)
- [x] **AUDIT-02**: Tamper-evident logging -- hash-chained (Merkle tree) append-only audit logs with cryptographic integrity verification
- [x] **AUDIT-03**: Data lineage tracking -- every value carries provenance chain (origin, transformations, handlers)

### Security Compiler Passes (SECPASS)

- [x] **SECPASS-01**: Constant-time compiler pass verifies cryptographic code has no secret-dependent branches or memory access patterns
- [x] **SECPASS-02**: Contract programming -- `@requires` / `@ensures` / `@invariant` pre/post conditions checked at compile time
- [x] **SECPASS-03**: Property-based testing -- `@property fn(x: i32) { assert(...) }` integrated into `tallow test`

### Advanced Security (ADVSEC)

- [x] **ADVSEC-01**: Zero-knowledge proof circuit compilation from annotated Tallow functions (ZK-SNARK/STARK)
- [x] **ADVSEC-02**: `@enclave` annotation for SGX/TDX trusted execution environment awareness
- [x] **ADVSEC-03**: ARM MTE (Memory Tagging Extension) integration for hardware use-after-free detection
- [x] **ADVSEC-04**: CHERI capability hardware pointer support for spatial/temporal memory safety

### Differential Privacy (PRIV)

- [x] **PRIV-01**: `@epsilon(value)` annotation tracks differential privacy budget per function
- [x] **PRIV-02**: Laplace and Gaussian noise mechanisms as built-in primitives (`data.add_noise(epsilon: 0.1)`)
- [x] **PRIV-03**: Privacy budget accounting across function composition tracked at compile time -- compiler warns when budget approaches limit
- [x] **PRIV-04**: Data minimization enforcement -- `@purpose("analytics")` annotation blocks using data beyond declared purpose
- [x] **PRIV-05**: `Consent<T>` wrapper type -- data is unusable without valid consent chain, consent withdrawal propagation

### Privacy Enhancement (PRIVX)

- [x] **PRIVX-01**: `@jurisdiction(.eu)` on types -- cross-border data transfer is a compile error without adequacy decision
- [x] **PRIVX-02**: `@erasable` type qualifier -- compiler tracks all copies, `purge(user_id)` guarantees deletion across all storage
- [x] **PRIVX-03**: k-anonymity primitives -- `data.anonymize(k: 5)` generalizes/suppresses until k-anonymous
- [x] **PRIVX-04**: Synthetic data generation -- `Dataset.synthesize(schema, n: 1000)` produces statistically similar data with zero PII
- [x] **PRIVX-05**: `tallow pia` auto-generates Privacy Impact Assessment from code analysis
- [x] **PRIVX-06**: `@ai_risk_level(.high)` annotation for EU AI Act system classification and compliance
- [x] **PRIVX-07**: Homomorphic encryption -- `encrypted<T>` type for computation on ciphertext without decryption
- [x] **PRIVX-08**: Secure multi-party computation -- `@mpc` annotation for secret sharing across N parties

### Networking (NET)

- [x] **NET-01**: `QuicStream` first-class type with QUIC/HTTP3 support and 0-RTT connection establishment
- [x] **NET-02**: `@dns_policy(.doh)` annotation -- all DNS queries encrypted via DNS-over-HTTPS by default
- [x] **NET-03**: `@fingerprint(.chrome_120)` -- JA3/JA4 TLS client hello fingerprint mimicry controlled by annotation
- [x] **NET-04**: `WebSocket.connect(url)` with typed message sending/receiving as a language primitive
- [x] **NET-05**: `TorPool` type (like IPPool but onion-routed) with circuit management and `OnionAddr` type for hidden services
- [x] **NET-06**: `ProxyChain([socks5, http, tor])` -- multi-hop proxy chaining with per-hop rotation
- [x] **NET-07**: `@identity` annotation for mTLS/zero-trust -- every connection has SPIFFE identity
- [x] **NET-08**: `Tunnel.wireguard(endpoint, key)` as first-class type for WireGuard VPN tunnels
- [x] **NET-09**: `PacketCapture.start(interface)` -- pcap network capture as a language primitive
- [x] **NET-10**: gRPC client/server support with protobuf code generation
- [x] **NET-11**: `TrafficShape` type -- padding, constant-rate transmission, cover traffic for traffic analysis resistance
- [x] **NET-12**: `Transport.obfs4()` / `.meek()` / `.snowflake()` -- pluggable transports for censorship resistance
- [x] **NET-13**: `MeshNode` type -- peer-to-peer overlay networking with gossip protocol and DHT

### OSINT Primitives (OSINT)

- [x] **OSINT-01**: `Target.domain()` / `.ip()` / `.email()` / `.org()` -- typed intelligence seed with provenance tracking
- [x] **OSINT-02**: `target.enumerate_subdomains(sources: [.ct_logs, .dns_brute])` -- multi-source subdomain enumeration
- [x] **OSINT-03**: `TechStack.detect(url)` -- Wappalyzer-equivalent technology fingerprinting with typed results
- [x] **OSINT-04**: `DomainIntel.whois()`, `.dns_history()`, `ASNIntel.lookup()` -- typed domain/IP/ASN intelligence
- [x] **OSINT-05**: `EmailIntel.breach_check()`, `.check_spf()`, `.check_dmarc()` -- email intelligence with privacy-safe breach checking (count only, no passwords)
- [x] **OSINT-06**: `bytes.parse_document().metadata` -- PDF/Office metadata extraction and image EXIF/GPS extraction with private type enforcement
- [x] **OSINT-07**: `IntelGraph` -- first-class typed entity graph with Admiralty confidence codes, typed nodes/edges, STIX 2.1 export
- [x] **OSINT-08**: `ioc.enrich(sources: [.virustotal, .abuseipdb, .shodan])` -- unified IOC enrichment across threat intelligence APIs
- [x] **OSINT-09**: `WebArchive.snapshots(url)` / `.diff()` -- Wayback Machine integration for temporal web intelligence
- [x] **OSINT-10**: `Scanner.syn_scan(range, ports)` with `ScanScope` compile-time enforcement -- cannot scan outside authorized range
- [x] **OSINT-11**: `ScanDB.query(filter)` -- unified Shodan/Censys/FOFA interface with typed `ScanRecord` results
- [x] **OSINT-12**: `@opsec(profile: name)` -- compiler-enforced identity compartmentalization preventing cross-profile resource sharing
- [x] **OSINT-13**: `IntelReport.build {}` -- typed intelligence reports with Admiralty codes, confidence scoring, multi-format export (STIX/PDF/HTML)

### Package Manager Extended (PKGX)

- [x] **PKGX-01**: Workspace support with shared lockfile and inter-package dependencies in monorepo layout
- [x] **PKGX-02**: Hosted package registry server (`pkg.tallow-lang.org`) with package publishing, search, and download
- [x] **PKGX-03**: `@legal` propagation through transitive dependency tree -- legal basis requirements compose across packages
- [x] **PKGX-04**: Package interface files (`.nxi`) for cross-package type checking without source code
- [x] **PKGX-05**: Script runner with inline dependency declarations (`tallow run --script`)

### Stdlib Extended (STDX)

- [x] **STDX-01**: `fs.watch(path)` for filesystem change notifications with callback
- [x] **STDX-02**: io_uring backend for async filesystem I/O (Linux only)
- [x] **STDX-03**: `html.parse(str)` with CSS selector queries returning typed DOM nodes
- [x] **STDX-04**: ML-DSA post-quantum digital signature generation and verification
- [x] **STDX-05**: `net.listen()` raw TCP/UDP socket server with connection handling

### Language Evolution (LANG)

- [x] **LANG-01**: Self-hosting -- Tallow compiler written in Tallow (bootstrap from Rust compiler)
- [x] **LANG-02**: Cross-compilation -- `tallow build --target arm64-linux` from any host platform
- [x] **LANG-03**: WebAssembly target -- `tallow build --target wasm` for browser and WASI environments
- [x] **LANG-04**: macOS support -- native ARM64 (Apple Silicon) and x86-64 binary generation
- [x] **LANG-05**: Async runtime -- `async/await` with io_uring (Linux) or IOCP (Windows) backend
- [x] **LANG-06**: Generics in codegen -- LLVM monomorphization for generic function/struct compilation
- [x] **LANG-07**: Trait system -- interfaces/protocols for polymorphism with compile-time dispatch
- [x] **LANG-08**: Testing framework -- `tallow test` runs `.tl` test files with assertions, setup/teardown, and coverage

### Post-Quantum Cryptography Extended (PQC)

- [x] **PQC-01**: SLH-DSA (SPHINCS+) stateless hash-based digital signatures -- NIST FIPS 205
- [x] **PQC-02**: FALCON lattice-based signatures -- compact signatures (666 bytes at NIST Level 1)
- [x] **PQC-03**: FrodoKEM conservative lattice KEM -- plain LWE, highest confidence PQC KEM
- [x] **PQC-04**: Classic McEliece code-based KEM -- 40+ years of cryptanalysis, NIST Round 4 finalist
- [x] **PQC-05**: Hybrid PQC+classical key exchange modes -- `KeyExchange.hybrid(.ml_kem_768, .x25519)`

### Threshold & Group Signatures (TSIG)

- [ ] **TSIG-01**: FROST threshold Schnorr signatures -- t-of-n distributed signing with DKG
- [ ] **TSIG-02**: Blind signatures -- signer signs without seeing content
- [ ] **TSIG-03**: Ring signatures -- sign on behalf of ad-hoc group without revealing which member
- [ ] **TSIG-04**: Group signatures with revocation -- group manager can reveal signer identity
- [ ] **TSIG-05**: BLS signatures with pairing-based cryptography -- aggregatable (N -> 1)
- [ ] **TSIG-06**: Multi-signatures (MuSig2) -- aggregated Schnorr multi-party signatures

### Cryptographic Protocols (CPROT)

- [ ] **CPROT-01**: Noise Framework protocol suite -- `.XX` / `.IK` / `.NK` authenticated key exchange
- [ ] **CPROT-02**: Signal Protocol -- Double Ratchet + X3DH for E2E encrypted messaging
- [ ] **CPROT-03**: OPAQUE asymmetric PAKE -- server never sees password
- [ ] **CPROT-04**: SRP-6a -- zero-knowledge password proof, RFC 5054
- [ ] **CPROT-05**: SPAKE2 / CPace balanced PAKE -- peer-to-peer password auth without PKI

### Advanced Cryptographic Primitives (APRIM)

- [ ] **APRIM-01**: VRF (Verifiable Random Function) -- verifiable pseudorandom output
- [ ] **APRIM-02**: Bulletproofs range proofs -- ZK range proofs without trusted setup
- [ ] **APRIM-03**: Searchable symmetric encryption (SSE) -- query encrypted data without decryption
- [ ] **APRIM-04**: Format-preserving encryption (FPE FF1/FF3-1) -- ciphertext preserves format
- [ ] **APRIM-05**: Anonymous credentials (Idemix/U-Prove) -- selective attribute disclosure
- [ ] **APRIM-06**: Oblivious transfer (1-of-N OT) -- foundational MPC primitive

### Key Infrastructure (KINF)

- [x] **KINF-01**: HSM integration via PKCS#11 -- key operations never leave hardware
- [x] **KINF-02**: Key wrapping (AES-KW / AES-KWP) -- NIST SP 800-38F compliant
- [x] **KINF-03**: HKDF key derivation -- RFC 5869 extract-and-expand
- [x] **KINF-04**: X.509 certificate operations -- generate, verify chain, check revocation
- [x] **KINF-05**: PASETO v4 tokens -- secure JWT alternative with versioned protocols

### Privacy-Enhancing Cryptography (PCRYP)

- [ ] **PCRYP-01**: Private Set Intersection (PSI) -- compute intersection without revealing non-intersecting elements
- [ ] **PCRYP-02**: OPRF -- server learns nothing about input, client learns nothing about key
- [ ] **PCRYP-03**: Shamir secret sharing -- t-of-n threshold reconstruction
- [ ] **PCRYP-04**: Distributed key generation (DKG) -- no single party knows private key

### Symmetric Cryptography Extended (SYM)

- [x] **SYM-01**: AES-GCM-SIV nonce-misuse resistant AEAD -- RFC 8452
- [x] **SYM-02**: AEGIS-128L / AEGIS-256 hardware-accelerated AEAD -- 2-4x faster than AES-GCM
- [x] **SYM-03**: XChaCha20-Poly1305 extended nonce AEAD -- 192-bit nonce
- [x] **SYM-04**: SHA-3 derived constructions -- KMAC, TupleHash, ParallelHash (NIST SP 800-185)
- [x] **SYM-05**: SipHash for hash table protection -- hash-flooding DoS resistant
- [x] **SYM-06**: Poly1305 standalone MAC and GMAC -- Carter-Wegman universal hashing

### Digital Forensics (FORS)

- [ ] **FORS-01**: `EvidenceChain<T>` type -- cryptographically linked chain of custody with hash-chained evidence records, timestamps, and handler identity
- [ ] **FORS-02**: `MemoryDump.parse(bytes)` -- process memory forensics with string extraction, heap analysis, PE/ELF header detection, and entropy-based encrypted region identification
- [ ] **FORS-03**: `DiskImage.mount(path)` -- forensic disk image mounting (E01/raw/VHD) with filesystem timeline reconstruction and deleted file recovery
- [ ] **FORS-04**: `FileCarver.scan(image, signatures)` -- signature-based file carving from disk images with JPEG, PDF, ZIP, Office, and custom magic byte patterns
- [ ] **FORS-05**: `NetworkCapture.reconstruct(pcap)` -- PCAP session reconstruction with TCP stream reassembly, protocol dissection (HTTP/DNS/TLS), and artifact extraction
- [ ] **FORS-06**: `VolatileData.collect()` -- live system volatile data collection (processes, connections, files, modules) with forensic soundness guarantees
- [ ] **FORS-07**: `Timeline.build(sources: [])` -- unified forensic timeline from multiple evidence sources with Plaso-compatible output
- [ ] **FORS-08**: `Registry.parse(hive_path)` -- Windows registry hive parsing with key/value extraction, deleted key recovery, and timestamp analysis
- [ ] **FORS-09**: `BrowserForensics.extract(profile_path)` -- browser artifact extraction (history, cookies, downloads, cache, passwords, bookmarks) across Chrome/Firefox/Edge
- [ ] **FORS-10**: `HashSet.match(evidence, known_db)` -- NSRL/custom hash set matching for known file identification and forensic triage
- [ ] **FORS-11**: `ArtifactParser.parse(path, type: .evtx)` -- parsers for Windows Event Logs, prefetch files, jump lists, shellbags, and OS artifacts
- [ ] **FORS-12**: `ForensicReport.generate(case)` -- automated forensic report with evidence inventory, timeline visualization, findings, and chain-of-custody documentation

### Incident Response (IR)

- [ ] **IR-01**: `Playbook.compile(steps)` -- SOAR-style playbooks that compile to verified executables with typed inputs/outputs and rollback
- [ ] **IR-02**: `Alert.triage(source, rules)` -- automated alert triage with severity scoring, deduplication, correlation, and false positive suppression
- [ ] **IR-03**: `IOCScanner.scan(host, indicators)` -- host-based IOC scanning across filesystem, registry, network connections, and scheduled tasks
- [ ] **IR-04**: `ContainmentAction.isolate(target, scope)` -- typed containment (network isolation, account disable, process kill) with approval workflows and audit logging
- [ ] **IR-05**: `IncidentTimeline.build(events)` -- incident timeline from heterogeneous log sources with MITRE ATT&CK technique mapping
- [ ] **IR-06**: `ThreatHunt.query(hypothesis, data_sources)` -- hypothesis-driven threat hunting with structured query execution across SIEM data
- [ ] **IR-07**: `MalwareQuarantine.contain(sample, sandbox)` -- safe malware handling with automatic sandbox detonation and behavioral report generation
- [ ] **IR-08**: `RecoveryPlan.execute(steps)` -- typed recovery with verification gates, rollback checkpoints, and service health monitoring
- [ ] **IR-09**: `LessonsLearned.compile(incident)` -- post-incident review with root cause analysis, timeline, impact assessment, and remediation tracking
- [ ] **IR-10**: `StixBundle.ingest(feed_url)` / `.export()` -- STIX 2.1 bundle import/export with TAXII server integration
- [ ] **IR-11**: `MitreMapping.classify(technique_id)` -- MITRE ATT&CK mapping with tactic/technique/sub-technique classification and detection coverage
- [ ] **IR-12**: `EscalationPolicy.define(severity_matrix)` -- typed escalation with notification chains, SLA tracking, and automatic timeout escalation
- [ ] **IR-13**: `ForensicImage.acquire(target, method: .live)` -- remote forensic acquisition (live/dead) with hash verification and bandwidth-aware transfer
- [ ] **IR-14**: `YaraRule.compile(source)` / `.scan(target)` -- YARA rule compilation and scanning as language primitives with typed match results
- [ ] **IR-15**: `SigmaRule.compile(yaml)` / `.search(logs)` -- Sigma detection rule compilation with backend-agnostic query generation

### Malware Analysis (MALW)

- [ ] **MALW-01**: `PEFile.parse(bytes)` / `ELFFile.parse(bytes)` / `MachO.parse(bytes)` -- binary format parsing with section/header/import/export extraction as typed structs
- [ ] **MALW-02**: `Disassembler.linear(bytes, arch)` / `.recursive(bytes, entry)` -- disassembly for x86/x64/ARM with instruction-level typed results
- [ ] **MALW-03**: `ControlFlowGraph.build(instructions)` -- CFG construction with basic block identification, dominance tree, and loop detection
- [ ] **MALW-04**: `SyscallTrace.monitor(process)` -- system call tracing with argument capture, return value logging, and behavioral pattern detection
- [ ] **MALW-05**: `StringExtractor.scan(bytes, min_len: 4)` -- multi-encoding string extraction (ASCII/UTF-8/UTF-16/Base64) with entropy scoring and IOC matching
- [ ] **MALW-06**: `UnpackEngine.detect_packer(sample)` / `.unpack(sample)` -- packer detection (UPX, Themida, VMProtect) and automated unpacking with OEP recovery
- [ ] **MALW-07**: `BehaviorReport.generate(trace)` -- behavioral analysis from syscall/API traces with MITRE ATT&CK mapping
- [ ] **MALW-08**: `Sandbox.detonate(sample, timeout, config)` -- isolated malware detonation with configurable environment and comprehensive behavior capture
- [ ] **MALW-09**: `Entropy.calculate(bytes, block_size)` -- block-level entropy for detecting encrypted/compressed/packed regions
- [ ] **MALW-10**: `ImportHasher.imphash(pe)` / `.ssdeep(bytes)` -- similarity hashing (imphash, ssdeep, tlsh) for malware family clustering

### Reverse Engineering (RENG)

- [ ] **RENG-01**: `Decompiler.lift(binary, arch)` -- binary-to-pseudocode with type recovery, variable naming, and control flow reconstruction
- [ ] **RENG-02**: `SymbolResolver.resolve(binary, sources)` -- symbol resolution from DWARF/PDB, export tables, and FLIRT-style signature matching
- [ ] **RENG-03**: `PatchEngine.patch(binary, address, bytes)` / `.hook(binary, target, detour)` -- binary patching and function hooking
- [ ] **RENG-04**: `TypeRecovery.analyze(binary)` -- struct layout, vtable identification, and calling convention detection from binary analysis
- [ ] **RENG-05**: `CrossReference.build(binary)` -- xref database for functions, data, strings with forward/backward reference tracking
- [ ] **RENG-06**: `Emulator.run(binary, arch, hooks)` -- lightweight binary emulation with instruction hooks, memory mapping, and register inspection
- [ ] **RENG-07**: `DiffEngine.compare(binary_a, binary_b)` -- binary diffing with function matching and semantic similarity scoring
- [ ] **RENG-08**: `ProtocolReverse.capture(traffic)` / `.infer_schema()` -- protocol RE from traffic with field boundary detection and state machine inference

### Threat Hunting (THUNT)

- [ ] **THUNT-01**: `HuntHypothesis.define(description, techniques, data_sources)` -- structured hypothesis with testable conditions and required data sources
- [ ] **THUNT-02**: `LogQuery.search(source, filter, timerange)` -- unified log search across heterogeneous sources with normalized output
- [ ] **THUNT-03**: `AnomalyDetector.baseline(data)` / `.detect(new_data)` -- statistical anomaly detection using z-score/IQR methods
- [ ] **THUNT-04**: `BehaviorChain.detect(events, pattern)` -- multi-event behavior chain detection with temporal ordering constraints
- [ ] **THUNT-05**: `ThreatModel.stride(system)` / `.attack_tree(goal)` -- STRIDE threat modeling and attack tree generation
- [ ] **THUNT-06**: `HuntNotebook.create(hypothesis)` -- interactive hunt notebook with embedded queries, visualizations, and evidence linking
- [ ] **THUNT-07**: `AttackSimulator.emulate(technique, target)` -- ATT&CK technique emulation for detection validation with safety constraints
- [ ] **THUNT-08**: `DetectionRule.generate(behavior)` -- automated detection rule generation (Sigma/YARA/Snort) from malicious behavior
- [ ] **THUNT-09**: `ThreatFeed.aggregate(sources)` -- multi-source threat intel aggregation with deduplication, confidence scoring, and staleness tracking
- [ ] **THUNT-10**: `HuntReport.compile(findings)` -- structured hunt report with hypothesis, methodology, findings, and recommended detections

### SAST & Taint Analysis (SAST)

- [ ] **SAST-01**: `Source<T>` / `Sink<T>` type qualifiers -- compiler tracks untrusted data flow to sensitive sinks, flags unvalidated paths as compile errors
- [ ] **SAST-02**: `@sanitizer` annotation marks functions as taint-breaking sanitization points converting `Source<T>` to safe `T`
- [ ] **SAST-03**: `TaintTracker.analyze(function)` -- interprocedural taint analysis with call graph construction and context sensitivity
- [ ] **SAST-04**: `SqlInjection.check(query)` -- compile-time SQL injection detection; string concatenation into SQL is a type error
- [ ] **SAST-05**: `XssCheck.validate(output)` -- compile-time XSS prevention; `Source<String>` cannot enter HTML without `@sanitizer`
- [ ] **SAST-06**: `CmdInjection.check(command)` -- compile-time command injection detection; `Source<String>` cannot reach `process.exec()`
- [ ] **SAST-07**: `PathTraversal.check(path)` -- compile-time path traversal detection; `Source<String>` cannot be used as filesystem path
- [ ] **SAST-08**: `DeserializationCheck.validate(input)` -- unsafe deserialization detection; untrusted bytes require schema validation
- [ ] **SAST-09**: `tallow sast` CLI command -- full SAST suite with SARIF output for CI/CD integration
- [ ] **SAST-10**: `@trusted_boundary` annotation marks taint analysis reset points with security contract documentation
- [ ] **SAST-11**: `SecretDetector.scan(source)` -- compile-time hardcoded secret detection via pattern matching and entropy analysis
- [ ] **SAST-12**: `DependencyAudit.check(lockfile)` -- transitive dependency vulnerability scanning against CVE/NVD with exploitability scoring

### Container Security (CNTR)

- [ ] **CNTR-01**: `ContainerImage.scan(reference)` -- image vulnerability scanning with layer-by-layer analysis and CVE matching
- [ ] **CNTR-02**: `Dockerfile.lint(path)` -- Dockerfile security linting (no root, minimal base, no secrets in build args)
- [ ] **CNTR-03**: `OciPolicy.enforce(image, policy)` -- container admission policies that compile to binary validators for K8s webhooks
- [ ] **CNTR-04**: `RuntimeMonitor.watch(container_id)` -- runtime behavior monitoring with syscall filtering and network auditing
- [ ] **CNTR-05**: `SeccompProfile.generate(binary)` -- automatic seccomp profile from binary analysis
- [ ] **CNTR-06**: `ImageSbom.generate(reference)` -- container SBOM with OS packages, app deps, and base image lineage
- [ ] **CNTR-07**: `SupplyChainVerify.check(image, policy)` -- Sigstore/cosign verification and SLSA attestation for images
- [ ] **CNTR-08**: `NetworkPolicy.generate(pod_spec)` -- K8s NetworkPolicy generation with least-privilege rules
- [ ] **CNTR-09**: `SecretManager.inject(container, secrets)` -- secure secret injection with rotation support
- [ ] **CNTR-10**: `RegistryScanner.audit(registry_url)` -- registry security audit (access, signing, vuln status, stale images)

### Cloud-Native Security (CLOUD)

- [ ] **CLOUD-01**: `IacScanner.check(path, framework)` -- IaC scanning for Terraform/CloudFormation/Pulumi misconfigurations
- [ ] **CLOUD-02**: `CloudPolicy.enforce(provider, rules)` -- cloud policy enforcement across AWS/Azure/GCP with drift detection
- [ ] **CLOUD-03**: `IdentityAudit.analyze(provider)` -- IAM audit with privilege escalation path detection and least-privilege recommendations
- [ ] **CLOUD-04**: `StorageScan.check(bucket)` -- cloud storage audit (public access, encryption, versioning, logging)
- [ ] **CLOUD-05**: `ServiceMesh.verify(config)` -- service mesh security validation (mTLS, authz policies, traffic encryption)
- [ ] **CLOUD-06**: `CloudTrail.analyze(logs)` -- cloud audit log analysis with anomaly detection and compliance reporting
- [ ] **CLOUD-07**: `KubeAudit.scan(cluster)` -- K8s cluster security audit (RBAC, pod security, network policies, secrets)
- [ ] **CLOUD-08**: `ServerlessGuard.check(function)` -- serverless security (IAM, event injection, cold start timing, deps)
- [ ] **CLOUD-09**: `MultiCloudPolicy.unify(providers)` -- unified multi-cloud policy with normalized compliance reporting
- [ ] **CLOUD-10**: `CostSecurity.analyze(usage)` -- cost anomaly detection for cryptomining or resource abuse

### DevSecOps Pipeline (DEVSEC)

- [ ] **DEVSEC-01**: `Pipeline.define(stages)` -- security pipeline with typed stages and dependency resolution
- [ ] **DEVSEC-02**: `SecurityGate.enforce(criteria)` -- deployment gates blocking on vulnerability/compliance thresholds
- [ ] **DEVSEC-03**: `SbomGenerator.create(project)` -- CycloneDX/SPDX SBOM covering source deps, build tools, and runtime
- [ ] **DEVSEC-04**: `SecretScanner.precommit(diff)` -- pre-commit secret detection with patterns and allowlists
- [ ] **DEVSEC-05**: `VulnTracker.correlate(scan_results)` -- vulnerability correlation with deduplication, prioritization, and SLA tracking
- [ ] **DEVSEC-06**: `ComplianceCheck.continuous(standard, codebase)` -- continuous compliance monitoring (CIS, NIST 800-53, OWASP)
- [ ] **DEVSEC-07**: `PolicyAsCode.compile(rules)` -- security policies to binary validators with sub-ms evaluation
- [ ] **DEVSEC-08**: `ThreatModelSync.update(architecture, code_changes)` -- automated threat model updates from code changes
- [ ] **DEVSEC-09**: `SecurityMetrics.dashboard(project)` -- MTTR, vulnerability density, scan coverage, SLA compliance metrics
- [ ] **DEVSEC-10**: `ReleaseVerify.attest(binary, checks)` -- cryptographic release attestation
- [ ] **DEVSEC-11**: `InfraTest.security(environment)` -- automated infrastructure penetration testing
- [ ] **DEVSEC-12**: `ChangeRisk.score(diff)` -- code change risk scoring by file sensitivity and test coverage

### API Security (APISEC)

- [ ] **APISEC-01**: `ApiSchema.validate(spec)` -- OpenAPI/GraphQL security validation (auth, rate limits, input validation)
- [ ] **APISEC-02**: `RateLimit.enforce(endpoint, policy)` -- typed rate limiting (fixed/sliding/token bucket) per-client and per-endpoint
- [ ] **APISEC-03**: `InputValidator.schema(type)` -- compile-time input validation schema from Tallow structs
- [ ] **APISEC-04**: `AuthzPolicy.enforce(endpoint, rules)` -- RBAC/ABAC/ReBAC authorization with policy caching
- [ ] **APISEC-05**: `ApiFuzzer.test(spec, endpoint)` -- schema-aware API fuzzing with BOLA/IDOR detection
- [ ] **APISEC-06**: `GraphqlGuard.check(query, policy)` -- GraphQL depth/complexity limiting and field-level authz
- [ ] **APISEC-07**: `ApiInventory.discover(codebase)` -- automatic API discovery with shadow API detection
- [ ] **APISEC-08**: `JwtValidator.verify(token, policy)` -- JWT validation with algorithm confusion prevention

### Observability & Telemetry (OTEL)

- [ ] **OTEL-01**: `Span.start(name, attributes)` / `.end()` -- OpenTelemetry distributed tracing with automatic context propagation
- [ ] **OTEL-02**: `Metric.counter(name)` / `.histogram(name)` / `.gauge(name)` -- typed metric instruments with cardinality management
- [ ] **OTEL-03**: `Log.structured(level, message, fields)` -- structured logging with trace context injection and privacy-aware redaction
- [ ] **OTEL-04**: `Exporter.otlp(endpoint)` / `.prometheus()` / `.jaeger()` -- telemetry export with batching and retry
- [ ] **OTEL-05**: `AlertRule.define(metric, condition, action)` -- typed alert rules with suppression, grouping, and routing
- [ ] **OTEL-06**: `SLI.define(metric, threshold)` / `SLO.track(sli, target)` -- SLI/SLO with error budget and burn rate alerting
- [ ] **OTEL-07**: `AnomalyDetect.monitor(metric, model)` -- real-time anomaly detection (z-score, MAD, Holt-Winters)
- [ ] **OTEL-08**: `TraceSampler.configure(strategy)` -- intelligent trace sampling (head/tail, priority, rate-limiting)
- [ ] **OTEL-09**: `CorrelationEngine.link(traces, metrics, logs)` -- automatic signal correlation by shared context
- [ ] **OTEL-10**: `HealthCheck.define(service, checks)` -- typed health checks with dependency mapping and circuit breaking

### AI/ML Security (AIML)

- [ ] **AIML-01**: `UntrustedPrompt<T>` type -- prompt injection is a type error; requires `@prompt_sanitizer` processing
- [ ] **AIML-02**: `ModelProvenance.track(model, training_data, pipeline)` -- cryptographic model lineage from training to deployment
- [ ] **AIML-03**: `BiasDetector.audit(model, dataset, protected_attrs)` -- disparate impact analysis across protected attributes
- [ ] **AIML-04**: `FairnessConstraint<T>` -- compile-time fairness enforcement (demographic parity, equalized odds)
- [ ] **AIML-05**: `ModelCard.generate(model, evaluations)` -- automated model cards with use, limitations, and ethics
- [ ] **AIML-06**: `AdversarialTest.fuzz(model, inputs)` -- adversarial input generation with perturbation bounds
- [ ] **AIML-07**: `ExplainabilityReport.generate(model, prediction)` -- SHAP/LIME-style feature attribution and counterfactuals
- [ ] **AIML-08**: `DataPoisonDetect.scan(dataset)` -- training data poisoning detection with outlier and backdoor analysis
- [ ] **AIML-09**: `ModelEncrypt.protect(model, key)` -- model IP protection with encrypted inference and watermarking
- [ ] **AIML-10**: `PromptGuard.filter(input, policy)` -- jailbreak detection, content policy, and PII redaction
- [ ] **AIML-11**: `InferenceAudit.log(model, input, output)` -- auditable inference logging with latency and cost tracking
- [ ] **AIML-12**: `ModelRegistry.publish(model, metadata)` -- model registry with versioning, A/B testing, and rollback

### Hardware Security (HWSEC)

- [ ] **HWSEC-01**: `Tpm.quote(pcr_selection)` / `.seal(data, policy)` / `.unseal(sealed)` -- TPM 2.0 attestation and sealed storage
- [ ] **HWSEC-02**: `Fido2.register(origin, user)` / `.authenticate(origin, challenge)` -- FIDO2/WebAuthn passwordless auth
- [ ] **HWSEC-03**: `Hsm.generate_key(algo, attrs)` / `.sign(key_handle, data)` -- HSM via PKCS#11, keys never leave hardware
- [ ] **HWSEC-04**: `Tee.enclave(code_block)` -- SGX/TDX/SEV-SNP trusted execution with attestation
- [ ] **HWSEC-05**: `SecureBoot.verify(chain)` -- firmware-to-OS boot chain verification
- [ ] **HWSEC-06**: `SideChannel.mitigate(function, level)` -- cache timing, power analysis, EM emanation mitigation
- [ ] **HWSEC-07**: `PhysicalToken.bind(device)` -- hardware token binding with anti-cloning verification
- [ ] **HWSEC-08**: `MemoryEncrypt.enable(region)` -- AMD SME/SEV, Intel TME/MKTME memory encryption
- [ ] **HWSEC-09**: `FirmwareUpdate.verify(image, signature)` -- secure firmware update with rollback protection
- [ ] **HWSEC-10**: `HardwareRng.read(bytes)` -- RDRAND/RDSEED access with health monitoring and entropy assessment

### Safety-Critical Systems (SAFETY)

- [ ] **SAFETY-01**: `SIL<N>` type (N=1..4) -- IEC 61508 safety integrity level; higher SIL cannot depend on lower without explicit downgrade
- [ ] **SAFETY-02**: `ASIL<Level>` type (A/B/C/D) -- ISO 26262 automotive safety with decomposition rules
- [ ] **SAFETY-03**: `Redundancy.vote(channels, strategy: .tmr)` -- N-modular redundancy (TMR, 2oo3, weighted) as language primitives
- [ ] **SAFETY-04**: `Watchdog.configure(timeout, action)` -- watchdog timer with deadlock detection
- [ ] **SAFETY-05**: `StateMachine.define(states, transitions)` -- verified state machines with exhaustive transitions and deadlock/livelock detection
- [ ] **SAFETY-06**: `FailSafe.define(condition, safe_state)` -- automatic safe state transitions on error
- [ ] **SAFETY-07**: `SafetyCase.generate(system)` -- automated safety case generation (GSN notation)
- [ ] **SAFETY-08**: `WCET.analyze(function)` -- worst-case execution time analysis for real-time constraints

### Embedded/IoT Security (IOT)

- [ ] **IOT-01**: `FirmwareSigner.sign(image, key)` / `FirmwareVerify.check(image, cert)` -- firmware signing with anti-rollback
- [ ] **IOT-02**: `SecureOta.update(device, image)` -- secure OTA with delta updates, integrity verification, and auto-rollback
- [ ] **IOT-03**: `DeviceIdentity.provision(device, cert)` -- X.509 device identity with automated renewal and revocation
- [ ] **IOT-04**: `LightweightCrypto.encrypt(data, algo: .ascon)` -- ASCON/PHOTON/GIFT for resource-constrained devices
- [ ] **IOT-05**: `ProtocolFuzzer.test(target, protocol: .mqtt)` -- MQTT/CoAP/Zigbee/BLE fuzzing with crash detection
- [ ] **IOT-06**: `DeviceAttestation.verify(device, evidence)` -- remote attestation with software measurement and trust scoring
- [ ] **IOT-07**: `EdgeCompute.secure(function, constraints)` -- secure edge computation with resource budgeting and result attestation

### Quantum-Safe Infrastructure (QSAFE)

- [ ] **QSAFE-01**: `CryptoAgility.migrate(old, new)` -- crypto agility with compile-time deprecation and automated migration
- [ ] **QSAFE-02**: `HarvestGuard.protect(data, shelf_life)` -- harvest-now-decrypt-later protection with quantum-safe re-encryption
- [ ] **QSAFE-03**: `QuantumKeyDistribution.session(endpoint)` -- QKD integration with classical fallback
- [ ] **QSAFE-04**: `PqcMigration.audit(codebase)` -- classical crypto audit with replacement recommendations
- [ ] **QSAFE-05**: `HybridCert.generate(classical, pqc)` -- dual-key X.509 certificates for transition compatibility
- [ ] **QSAFE-06**: `CryptoInventory.scan(project)` -- algorithm inventory with NIST deprecation timeline mapping
- [ ] **QSAFE-07**: `QuantumRandom.generate(bytes)` -- QRNG hardware/cloud integration with CSPRNG fallback
- [ ] **QSAFE-08**: `PqcBenchmark.compare(algorithms, workload)` -- PQC benchmarking (key size, sig size, throughput)
- [ ] **QSAFE-09**: `CryptoPolicy.enforce(project, standard)` -- project-wide algorithm policy with min key sizes and deprecation dates
- [ ] **QSAFE-10**: `QuantumThreatModel.assess(system)` -- quantum vulnerability timeline assessment

### Regulatory Compliance (REG)

- [ ] **REG-01**: `PHI<T>` type -- HIPAA Protected Health Information; cannot log, transmit unencrypted, or store without BAA
- [ ] **REG-02**: `ePHI<T>` type -- electronic PHI with encryption at rest, access logging, integrity verification, and audit trail
- [ ] **REG-03**: `@baa_required` annotation -- BAA enforcement on PHI/ePHI across organizational boundaries
- [ ] **REG-04**: `PciScope.isolate(function)` -- PCI-DSS cardholder data environment isolation at compile time
- [ ] **REG-05**: `@pci_dss(level: 1)` -- PCI compliance enforcement with SAQ determination and controls verification
- [ ] **REG-06**: `Soc2Control.monitor(control_id, evidence)` -- SOC 2 Type II continuous monitoring with auditor-ready evidence
- [ ] **REG-07**: `Nis2Incident.report(severity, details, deadline)` -- NIS2 24h/72h statutory deadline enforcement
- [x] **REG-08**: `DoraIct.report(incident, timeline)` -- DORA ICT incident classification and regulatory notification
- [ ] **REG-09**: `Iso27001Control.map(control_id, implementation)` -- ISO 27001 Annex A control mapping as annotations
- [ ] **REG-10**: `ComplianceReport.generate(standard, scope)` -- automated compliance reports with gap analysis
- [ ] **REG-11**: `RegulatoryChange.monitor(jurisdictions)` -- regulatory change monitoring with codebase impact analysis
- [ ] **REG-12**: `CrossBorderTransfer.validate(data, source, dest)` -- Schrems II validation with SCCs, BCRs, and adequacy decisions

### Data Governance (DGOV)

- [ ] **DGOV-01**: `DataLineage.track(value)` -- automatic lineage tracking through all transformations
- [ ] **DGOV-02**: `Classification<Level, T>` type -- `Public`/`Internal`/`Confidential`/`Restricted` with flow enforcement
- [ ] **DGOV-03**: `@retention(duration)` -- compile-time retention enforcement with copy tracking
- [ ] **DGOV-04**: `CrossBorderFlow.validate(data, regions)` -- data residency enforcement preventing cross-border leaks
- [ ] **DGOV-05**: `DataMinimization.verify(collection, purpose)` -- compile-time proportionality verification
- [ ] **DGOV-06**: `DataCatalog.register(dataset, metadata)` -- automated catalog with schema detection and ownership tracking
- [ ] **DGOV-07**: `AccessControl.rbac(resource, role)` / `.abac(resource, attrs)` -- typed access control with compile-time validation
- [ ] **DGOV-08**: `DataQuality.validate(dataset, rules)` -- completeness, accuracy, consistency, and timeliness checks
- [ ] **DGOV-09**: `PurposeLimitation.enforce(data, purposes)` -- prevents repurposing data without consent
- [ ] **DGOV-10**: `AnonymizationVerify.check(dataset, technique)` -- re-identification risk assessment and compliance scoring

### Audit & Evidence (EVID)

- [ ] **EVID-01**: `AuditLog.append(event, metadata)` -- immutable Merkle tree audit log with tamper detection
- [ ] **EVID-02**: `ChainOfCustody.record(evidence, handler, action)` -- cryptographically linked custody transfers
- [ ] **EVID-03**: `@legal_hold(case_id)` -- legal hold preventing deletion, propagating to all copies
- [ ] **EVID-04**: `EvidenceExport.package(items, format)` -- court-admissible evidence packaging with hash manifests
- [ ] **EVID-05**: `ComplianceEvidence.collect(control, artifacts)` -- automated evidence collection with timestamp verification
- [ ] **EVID-06**: `AuditTrail.query(filter, timerange)` -- audit querying with cryptographic integrity verification
- [ ] **EVID-07**: `RetentionEnforce.purge(policy)` -- cryptographic proof of deletion with audit trail
- [ ] **EVID-08**: `WitnessSign.attest(evidence, signer)` -- multi-party digital witness attestation
- [ ] **EVID-09**: `IntegrityVerify.check(log, root_hash)` -- Merkle proof of inclusion/exclusion
- [ ] **EVID-10**: `DisputeResolution.evidence(claim, data)` -- structured evidence for dispute resolution

### Legal Tech (LTECH)

- [ ] **LTECH-01**: `Contract.parse(document)` / `.extract_obligations()` -- obligation extraction with deadlines and parties
- [ ] **LTECH-02**: `SlaMonitor.track(agreement, metrics)` -- SLA breach detection with penalty calculation
- [ ] **LTECH-03**: `EDiscovery.collect(scope, custodians)` -- eDiscovery with privilege filtering and EDRM support
- [ ] **LTECH-04**: `PrivilegeFilter.apply(documents, attorney_list)` -- attorney-client privilege analysis
- [ ] **LTECH-05**: `RegulatoryFiling.prepare(authority, data)` -- regulatory filing with format validation and deadline tracking
- [ ] **LTECH-06**: `IpProtection.watermark(content, key)` -- invisible watermarking and distribution detection
- [ ] **LTECH-07**: `ComplianceCalendar.schedule(obligations)` -- deadline tracking with reminders and escalation
- [ ] **LTECH-08**: `DataSubjectRequest.handle(type, subject)` -- automated DSAR (access/rectify/erase/port) with SLA tracking

### Ethics & Responsible AI (ETHICS)

- [ ] **ETHICS-01**: `@ai_ethics(principles)` -- ethical AI declaration with compile-time verification
- [ ] **ETHICS-02**: `TransparencyReport.generate(system)` -- AI transparency report with data sources, architecture, and limitations
- [ ] **ETHICS-03**: `ConsentManager.request(subject, purpose, scope)` -- granular consent with withdrawal propagation
- [ ] **ETHICS-04**: `HumanInLoop.require(decision_type, confidence_threshold)` -- human review for high-stakes decisions
- [ ] **ETHICS-05**: `ImpactAssessment.algorithmic(system, affected_groups)` -- algorithmic impact with risk scoring
- [ ] **ETHICS-06**: `AccountabilityChain.record(decision, actors, rationale)` -- decision accountability tracking
- [ ] **ETHICS-07**: `RightToExplanation.provide(decision, subject)` -- GDPR Article 22 decision explanation
- [ ] **ETHICS-08**: `EthicsReview.gate(system, board)` -- ethics board approval gate for high-risk AI deployment
- [ ] **ETHICS-09**: `ContentModeration.classify(content, policy)` -- policy-based content classification with appeals
- [ ] **ETHICS-10**: `ChildSafety.enforce(system, age_verification)` -- COPPA/Age Appropriate Design Code compliance

## v0.5 Requirements (Deferred)

None -- all features included in v0.4.

## Out of Scope

| Feature | Reason |
|---------|--------|
| GPU/TPU offload stdlib | Phase 3 of original roadmap (years 2-5) |
| Mobile compilation (iOS/Android) | Phase 3 per original roadmap |
| Formal verification (Lean 4) | Phase 2 (2028-2032), research-phase item |
| Mechanistic interpretability | Phase 3 (2032-2038), too speculative |
| Browser runtime (Tallow in browser) | Phase 3 per original roadmap |
| DPDK kernel bypass | Needs dedicated hardware testing, deferred |
| Embedded LLM inference (llama.cpp) | Ollama HTTP is current approach |

## Domain 38: Codegen Parity

Close the interpreter-codegen gap from 32% to 90%+.

| ID | Requirement | Priority | Acceptance Criteria |
|----|-------------|----------|---------------------|
| CGEN-01 | while/for loop codegen | MUST | `while` and `for` loops compile to LLVM IR with correct br/phi patterns; loop-based programs produce identical output to interpreter |
| CGEN-02 | String method codegen | MUST | 30+ string methods (split, contains, trim, replace, starts_with, ends_with, to_upper, to_lower, substring, etc.) work in compiled binaries via C stdlib FFI |
| CGEN-03 | Array/Map collection method codegen | MUST | 40+ array methods (map, filter, fold, each, sort, zip, flatten, etc.) and 15+ map methods compile via closure dispatch or inline expansion |
| CGEN-04 | Enum data variants + range types | MUST | Enums with data fields compile to tagged unions; Range types compile to {start, end, step} structs with iteration support |
| CGEN-05 | Import system in codegen | MUST | DONE -- `import module` resolves .tl files, merges ASTs into single compilation unit; multi-file programs produce single binary |
| CGEN-06 | Stdlib codegen tier 1 (regex, process, rand, log, url, compress) | MUST | DONE (4/6) -- rand, log, process, url compile via C FFI; regex and compress deferred to tier 2 |
| CGEN-07 | Stdlib codegen tier 2 (crypto, http, net, db) | SHOULD | 4 complex stdlib modules compile via FFI; PQC crypto, HTTP client, TCP/UDP sockets, SQLite queries work in compiled binaries |
| CGEN-08 | Result/Option method codegen | MUST | Result methods (map, unwrap_or, and_then, is_ok/is_err) and Option methods compile; ? operator chain works in compiled code |

## Domain 39: TallowSync Desktop App

Cross-platform desktop GUI wrapping tallow's transfer/sync/crypto engine in a Tauri v2 + React 19 application.

| ID | Requirement | Priority | Acceptance Criteria |
|----|-------------|----------|---------------------|
| TSYNC-01 | Tauri v2 project scaffold | MUST | `cargo tauri dev` launches a desktop window with React 19 + Vite frontend and Rust backend depending on tallow lib crate |
| TSYNC-02 | shadcn/ui + Tailwind v4 setup | MUST | Dark-themed component library initialized with button, card, dialog components and Tailwind v4 JIT |
| TSYNC-03 | Filesystem IPC commands | MUST | list_directory, create_directory, delete_files, rename_file, get_file_info, get_drives exposed as typed Tauri commands |
| TSYNC-04 | Transfer IPC commands | MUST | copy_files, fast_copy, delta_sync wrapped as #[tauri::command] with Channel-based progress streaming throttled to 60fps |
| TSYNC-05 | Crypto IPC commands | MUST | encrypt_file, decrypt_file, hash_file, encrypt_directory, decrypt_directory bridged from tallow vault functions |
| TSYNC-06 | Dual file panel UI | MUST | Two resizable file panels with directory listings showing icon, name, size, date; double-click navigation; multi-select |
| TSYNC-07 | Layout components | MUST | Custom frameless title bar with window controls, collapsible sidebar with drive list, breadcrumb navigation, status bar |
| TSYNC-08 | TanStack Query integration | MUST | All Tauri commands wrapped in TanStack Query hooks with caching, invalidation, and mutation patterns |
| TSYNC-09 | Transfer queue UI | MUST | Active and completed transfers shown with progress bars, current file, speed, cancel button |
| TSYNC-10 | Encryption and sync dialogs | MUST | EncryptDialog with password input/validation; SyncConfigDialog with verify/delete-extra/jobs options |
| TSYNC-11 | System tray daemon | MUST | Tray icon with Show/Pause/Quit menu; close hides to tray; left-click restores window |
| TSYNC-12 | Settings and shortcuts | SHOULD | Settings dialog with persistence (Zustand + localStorage); 10+ keyboard shortcuts for common file ops |


## Traceability

| Requirement | Phase | Status |
|-------------|-------|--------|
| HARDEN-01..04 | Phase 18 | Pending |
| HARDEN-05..07 | Phase 24 | Pending |
| AUDIT-01..03 | Phase 24 | Pending |
| SECPASS-01..03 | Phase 25 | Pending |
| ADVSEC-01..04 | Phase 28 | Pending |
| PRIV-01..05 | Phase 21 | Complete |
| PRIVX-01..02 | Phase 21 | Partial (PRIVX-01 done) |
| PRIVX-03..04 | Phase 25 | Pending |
| PRIVX-05 | Phase 21 | Complete |
| PRIVX-06 | Phase 25 | Complete |
| PRIVX-07..08 | Phase 28 | Pending |
| NET-01..04, NET-09 | Phase 19 | Pending |
| NET-05..08, NET-10..12 | Phase 23 | Pending |
| NET-13 | Phase 28 | Complete |
| OSINT-01..06 | Phase 20 | Pending |
| OSINT-07..13 | Phase 22 | Pending |
| PKGX-01..05 | Phase 26 | Pending |
| STDX-01..05 | Phase 26 | Pending |
| LANG-01..08 | Phase 27 | Pending |
| PQC-01..05 | Phase 29 | Pending |
| KINF-01..05 | Phase 29 | Pending |
| SYM-01..06 | Phase 29 | Pending |
| TSIG-01..06 | Phase 30 | Pending |
| CPROT-01..05 | Phase 30 | Pending |
| APRIM-01..06 | Phase 31 | Pending |
| PCRYP-01..04 | Phase 31 | Pending |
| FORS-01..12 | Phase 32 | Pending |
| IR-01..15 | Phase 33 | Pending |
| MALW-01..10 | Phase 34 | Pending |
| RENG-01..08 | Phase 34 | Pending |
| THUNT-01..10 | Phase 35 | Pending |
| SAST-01..12 | Phase 36 | Pending |
| CNTR-01..10 | Phase 37 | Pending |
| CLOUD-01..10 | Phase 37 | Pending |
| DEVSEC-01..12 | Phase 38 | Pending |
| APISEC-01..08 | Phase 38 | Pending |
| OTEL-01..10 | Phase 39 | Pending |
| AIML-01..12 | Phase 40 | Pending |
| HWSEC-01..10 | Phase 41 | Pending |
| SAFETY-01..08 | Phase 42 | Pending |
| IOT-01..07 | Phase 42 | Pending |
| QSAFE-01..10 | Phase 43 | Pending |
| REG-01..12 | Phase 44 | Pending |
| DGOV-01..10 | Phase 45 | Pending |
| EVID-01..10 | Phase 45 | Pending |
| LTECH-01..08 | Phase 46 | Pending |
| ETHICS-01..10 | Phase 46 | Pending |
| CGEN-01..08 | Phase 47 | Pending |
| TSYNC-01..12 | Phase 48 | Pending |

**Coverage:**
- v0.4 requirements: 345 total
- Mapped to phases: 337
- Unmapped: 0

---
*Requirements defined: 2026-03-05*
*Last updated: 2026-03-22 -- added TallowSync desktop app requirements (TSYNC-01..12, 12 new, 345 total across 39 domains)*
