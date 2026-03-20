# Phase 28: Research Security - Research

**Researched:** 2026-03-07
**Domain:** Zero-knowledge proofs, trusted execution, hardware memory safety, homomorphic encryption, MPC, mesh networking
**Confidence:** MEDIUM

## Summary

Phase 28 covers six distinct advanced security domains that must be implemented as compiler annotations, type system extensions, interpreter builtins, and (where applicable) codegen support. The core challenge is that these are all DEEP research-grade cryptographic/hardware topics, but Tallow's implementation pattern is well-established: add AST annotations/types in parser, validate in compiler passes, simulate in interpreter, stub in codegen.

The key insight is that ALL of these features will be **simulated** at the interpreter level (the Tallow compiler does not actually generate ZK circuits or run on ARM MTE hardware). The implementation adds type-level guarantees and compile-time validation, with runtime simulation that demonstrates the programming model. This matches the project's established pattern from phases 19-27 where features like Tor, WireGuard, gRPC, SGX, etc. are simulated without real external dependencies.

**Primary recommendation:** Implement each domain as: (1) new annotation(s) or type(s) in the parser/AST, (2) a compiler validation pass, (3) interpreter builtins that simulate the behavior with realistic data structures, (4) tests proving the type system catches misuse. Do NOT add heavy external crate dependencies -- keep it simulated.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| ADVSEC-01 | ZK-SNARK/STARK circuit compilation from annotated Tallow functions | `@zk` annotation + ZkCircuit type + proof generation/verification builtins |
| ADVSEC-02 | `@enclave` annotation for SGX/TDX trusted execution environments | Compiler pass validates enclave constraints + attestation API |
| ADVSEC-03 | ARM MTE integration for hardware use-after-free detection | MTE type qualifier + compiler pass for tagged pointer validation |
| ADVSEC-04 | CHERI capability hardware pointer support | Capability type + spatial/temporal safety checks in compiler pass |
| PRIVX-07 | `encrypted<T>` type for homomorphic encryption computation on ciphertext | Generic wrapper type + arithmetic operator overloading on encrypted values |
| PRIVX-08 | `@mpc` annotation for secret sharing across N parties | Compiler pass validates party count + share/reconstruct builtins |
| NET-13 | `MeshNode` type with gossip protocol and DHT | Stdlib module with peer management, gossip, and key-value DHT |
</phase_requirements>

## Standard Stack

### Core (All simulated -- no new external crate dependencies)

| Component | Implementation | Purpose | Why Simulated |
|-----------|---------------|---------|---------------|
| ZK proofs | Interpreter builtins | Circuit compilation + proof gen/verify | Real arkworks/halo2 would add 50+ crate deps |
| SGX/TDX enclaves | Annotation pass + interpreter | TEE awareness + attestation | Requires actual SGX hardware |
| ARM MTE | Compiler pass + interpreter | Tagged memory safety | Requires ARM MTE hardware |
| CHERI capabilities | Compiler pass + interpreter | Capability pointer model | Requires CHERI hardware (Morello) |
| Homomorphic encryption | Type wrapper + interpreter | Computation on ciphertext | Real TFHE-rs would add 30+ deps |
| MPC | Annotation pass + interpreter | Secret sharing simulation | Real MPC requires network parties |
| Mesh networking | Stdlib module + interpreter | P2P overlay simulation | Real libp2p would add 100+ deps |

### Supporting (Existing project infrastructure)

| Component | Already Present | Used For |
|-----------|----------------|----------|
| Annotation system | `Vec<Annotation>` on FnDecl | @zk, @enclave, @mpc annotations |
| TypeExprKind::Generic | Generic type AST node | `encrypted<T>` type parsing |
| Compiler pass pattern | sandbox_pass, consttime_pass, etc. | New validation passes |
| Stdlib dispatch | stdlib/mod.rs router | MeshNode method dispatch |
| Value::Struct | Interpreter value type | ZkProof, MeshNode, Enclave result structs |
| Error code ranges | E0xxx-E14xx used | New E15xx-E17xx ranges |

### Alternatives Considered

| Instead of | Could Use | Why Not |
|------------|-----------|---------|
| Simulated ZK | arkworks-rs crate | 50+ transitive deps, 5+ minute compile |
| Simulated HE | tfhe-rs crate | 30+ deps, needs runtime key generation |
| Simulated mesh | rust-libp2p crate | 100+ deps, async runtime complexity |
| Simulated MPC | swanky/mpz crate | Research-quality only, massive dep tree |

## Architecture Patterns

### Recommended Project Structure

```
src/
  zk_pass.rs           # @zk annotation validation (E15xx)
  enclave_pass.rs      # @enclave annotation validation (E16xx)
  hw_safety_pass.rs    # ARM MTE + CHERI compiler checks (E17xx)
  he_pass.rs           # encrypted<T> type flow validation
  mpc_pass.rs          # @mpc annotation + party validation
  stdlib/
    mesh.rs            # MeshNode type + gossip + DHT builtins
```

### Pattern 1: Annotation-Driven Compiler Pass (ZK, Enclave, MPC)

**What:** New annotation parsed from `@name(args)` syntax, validated in a dedicated pass file.
**When to use:** For @zk, @enclave, @mpc -- function-level semantic annotations.
**Example:**

```rust
// In zk_pass.rs -- follows sandbox_pass.rs pattern exactly
pub struct ZkPass<'a> {
    program: &'a Program,
    pub diags: Diagnostics,
    zk_fns: HashSet<String>,
}

impl<'a> ZkPass<'a> {
    pub fn run(&mut self) {
        // Phase 1: Collect all @zk annotated functions
        for item in &self.program.items {
            if let Item::Fn(f) = item {
                for ann in &f.annotations {
                    if ann.name == "zk" {
                        self.validate_zk_annotation(f, ann);
                        self.zk_fns.insert(f.name.clone());
                    }
                }
            }
        }
        // Phase 2: Validate function bodies (no I/O, no side effects)
    }
}
```

### Pattern 2: Type Wrapper with Method Dispatch (encrypted<T>)

**What:** Generic wrapper type that intercepts arithmetic operations and method calls.
**When to use:** For `encrypted<T>` -- a type that changes how operations work.
**Example in interpreter:**

```rust
// In interp.rs, handle encrypted<T> in binary operations
Value::Encrypted { inner, scheme } => {
    // Homomorphic add: returns new Encrypted value
    match op {
        BinOp::Add => Value::Encrypted {
            inner: Box::new(he_add(left_inner, right_inner)),
            scheme: scheme.clone(),
        },
        // ...
    }
}
```

### Pattern 3: Struct-Based Stdlib Module (MeshNode)

**What:** New stdlib module with struct types dispatched through stdlib/mod.rs router.
**When to use:** For MeshNode -- a complex type with methods.
**Example:**

```rust
// In stdlib/mesh.rs
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "MeshNode.new" => Some(mesh_node_new(args)),
        "MeshNode.join" => Some(mesh_node_join(args)),
        "MeshNode.broadcast" => Some(mesh_node_broadcast(args)),
        "MeshNode.dht_get" => Some(mesh_dht_get(args)),
        "MeshNode.dht_put" => Some(mesh_dht_put(args)),
        _ => None,
    }
}
```

### Anti-Patterns to Avoid

- **Adding heavy crate dependencies:** Every prior advanced feature (Tor, WireGuard, gRPC, OSINT) was simulated. Do not break this pattern.
- **Implementing real ZK circuit compilation:** This would require a full constraint system, elliptic curve library, and proof system. Simulate it.
- **Making features hardware-dependent:** MTE/CHERI/SGX validation should work on any platform (compile-time checks + simulated runtime).
- **Mixing concerns across passes:** Each domain (ZK, enclave, HE, MPC, MTE/CHERI, mesh) should have its own pass or module file.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| ZK proof system | Custom circuit compiler | Simulated proof gen with hash-based "proofs" | Real ZK requires months of crypto engineering |
| SGX attestation | Real DCAP verification | Simulated attestation with mock quotes | Needs actual SGX hardware |
| Homomorphic ops | Real TFHE encryption | Simulated encrypted arithmetic with tagged values | Real HE has massive key/ciphertext overhead |
| MPC secret sharing | Real Shamir shares | Simulated share/reconstruct with XOR-based split | Real MPC needs network protocol |
| Gossip protocol | Full epidemic protocol | Simulated message propagation with in-memory peers | Real gossip needs actual network |
| DHT | Full Kademlia | Simulated key-value store with routing table | Real DHT needs UDP transport |

**Key insight:** The value of Phase 28 is the PROGRAMMING MODEL and TYPE-LEVEL GUARANTEES, not the cryptographic implementations. The compiler catches misuse at compile time; runtime is simulated.

## Common Pitfalls

### Pitfall 1: Scope Creep into Real Cryptography
**What goes wrong:** Attempting to implement actual ZK circuit compilation or FHE encryption.
**Why it happens:** These topics are deep and interesting; easy to over-engineer.
**How to avoid:** Every feature is a compiler pass + interpreter simulation. Real crypto is out of scope.
**Warning signs:** Adding crate dependencies, implementing elliptic curve math, writing LLVM intrinsics.

### Pitfall 2: encrypted<T> Type Conflicts with Existing Generic System
**What goes wrong:** `encrypted<T>` looks like `Result<T>` or `Option<T>` but needs special semantics.
**Why it happens:** The parser already handles generics, but encrypted needs arithmetic operator forwarding.
**How to avoid:** Implement `encrypted` as a recognized type name in typeck.rs (like `Result` and `Option`), with special binary operator handling in interp.rs.
**Warning signs:** Generic type resolution producing wrong inner types, operator dispatch failing.

### Pitfall 3: Error Code Range Collisions
**What goes wrong:** New E-codes collide with existing ranges.
**Why it happens:** 14 error code ranges already allocated (E01xx through E14xx).
**How to avoid:** Use E15xx for ZK, E16xx for enclave, E17xx for hardware safety (MTE/CHERI). HE and MPC validation errors can share ranges with their respective passes.
**Warning signs:** Duplicate error codes in tests.

### Pitfall 4: @zk Functions Must Be Pure
**What goes wrong:** Allowing I/O or side effects inside @zk functions makes them non-compilable to circuits.
**Why it happens:** ZK circuits are pure computation -- no network, filesystem, or print.
**How to avoid:** The ZK pass must reject any function body containing: network calls, filesystem ops, print/log, mutable global state access.
**Warning signs:** @zk functions that call fetch() or print() not flagged as errors.

### Pitfall 5: MeshNode Conflating Simulation Levels
**What goes wrong:** Some MeshNode methods try to actually open sockets while others are simulated.
**Why it happens:** Inconsistent simulation strategy across the module.
**How to avoid:** ALL MeshNode operations use in-memory simulation with global HashMap registries (same pattern as GrpcServer/GrpcClient in net.rs).
**Warning signs:** Tests that require actual network connectivity to pass.

## Code Examples

### @zk Annotation and ZK Proof Types (ADVSEC-01)

```nx
// ZK-annotated function compiles to a circuit
@zk(scheme: .groth16, curve: .bn254)
fn prove_age(birth_year: i32, current_year: i32) -> bool {
    current_year - birth_year >= 18
}

// Generate and verify proofs
let proof = ZkCircuit.prove(prove_age, [1990, 2026])
let valid = ZkCircuit.verify(proof)  // true, without revealing birth_year

// Compiler rejects side effects in @zk functions:
@zk(scheme: .groth16)
fn bad_zk(x: i32) -> i32 {
    print(x)  // E1500: I/O operation in @zk function
    x * 2
}
```

### @enclave Annotation (ADVSEC-02)

```nx
@enclave(platform: .sgx, min_tcb: "2024-01")
fn secure_compute(secret: secret Bytes) -> Bytes {
    let result = process(secret)
    result.encrypt()
}

// Attestation
let quote = Enclave.attest(secure_compute)
let valid = Enclave.verify_quote(quote)

// Compiler rejects untrusted code in enclave:
@enclave(platform: .sgx)
fn bad_enclave(data: Bytes) -> Bytes {
    fetch("https://external.com")  // E1600: network access in @enclave function
    data
}
```

### ARM MTE and CHERI (ADVSEC-03, ADVSEC-04)

```nx
// MTE: hardware memory tagging
@mte_tagged
fn safe_alloc(size: usize) -> []u8 {
    let buf = alloc(size)
    // Runtime: allocator tags memory, use-after-free detected by hardware
    buf
}

// CHERI: capability pointers
fn process_data(data: capability []u8) -> i32 {
    // Compiler enforces: capability pointers cannot be forged or widened
    // Bounds checked at hardware level
    data[0] as i32
}
```

### encrypted<T> Homomorphic Encryption (PRIVX-07)

```nx
// Encrypted computation without decryption
let key = FheKey.generate(scheme: .bfv, poly_degree: 4096)
let a: encrypted<i32> = 42.encrypt(key)
let b: encrypted<i32> = 10.encrypt(key)

// Arithmetic on ciphertext
let sum: encrypted<i32> = a + b        // homomorphic add
let prod: encrypted<i32> = a * b       // homomorphic multiply

// Decrypt only when needed
let result: i32 = sum.decrypt(key)      // 52

// Compiler prevents mixing encrypted and plaintext:
let bad = a + 5  // E: cannot add encrypted<i32> and i32 directly
```

### @mpc Secret Sharing (PRIVX-08)

```nx
@mpc(parties: 3, threshold: 2, protocol: .shamir)
fn compute_average(salaries: []encrypted<f64>) -> encrypted<f64> {
    let total = salaries.fold(0.0.encrypt(), { acc, s -> acc + s })
    total / salaries.len.encrypt()
}

// Each party provides their share
let shares = MpcSession.create(parties: 3)
shares[0].contribute(salary_a)
shares[1].contribute(salary_b)
shares[2].contribute(salary_c)
let result = shares.compute(compute_average)  // no party sees others' data
```

### MeshNode P2P Networking (NET-13)

```nx
// Create mesh node
let node = MeshNode.new(
    port: 9000,
    bootstrap: ["10.0.0.1:9000", "10.0.0.2:9000"]
)

// Join network
node.join()

// Gossip broadcast
node.broadcast("topic/prices", data.to_json())

// Subscribe to topic
node.subscribe("topic/prices") { msg ->
    let price = msg.json::<Price>()
    process(price)
}

// DHT operations
node.dht_put("key-123", value.to_bytes())
let found = node.dht_get("key-123")  // Result<Bytes>

// Peer discovery
let peers = node.peers()  // []PeerInfo
```

## State of the Art

| Domain | Current Standard | Implementation Approach | Hardware Required |
|--------|-----------------|------------------------|-------------------|
| ZK-SNARKs | Groth16, PLONK, STARKs | Simulated circuit + proof | No |
| SGX/TDX | Intel SGX2, TDX 1.5 | Annotation + attestation simulation | SGX hardware for real use |
| ARM MTE | ARMv8.5-A MTE | Compile-time tagging checks | ARM MTE hardware for real use |
| CHERI | Morello platform, CHERIoT | Capability type + bounds checks | CHERI hardware for real use |
| FHE | TFHE, BFV, CKKS schemes | encrypted<T> wrapper + simulated ops | No (but very slow) |
| MPC | Shamir, Garbled Circuits | @mpc + simulated sharing | No (needs network) |
| P2P Mesh | libp2p, Kademlia DHT | In-memory simulation | No |

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust #[test] |
| Config file | Cargo.toml |
| Quick run command | `cargo test --lib zk_pass mte cheri enclave he_pass mpc_pass mesh -- --test-threads=1` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test` |

### Phase Requirements to Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| ADVSEC-01 | @zk annotation validates pure functions, rejects I/O | unit | `cargo test zk_pass -x` | Wave 0 |
| ADVSEC-01 | ZkCircuit.prove/verify in interpreter | unit | `cargo test interp::tests::zk -x` | Wave 0 |
| ADVSEC-02 | @enclave rejects network/FS in enclave functions | unit | `cargo test enclave_pass -x` | Wave 0 |
| ADVSEC-02 | Enclave.attest/verify_quote returns structs | unit | `cargo test interp::tests::enclave -x` | Wave 0 |
| ADVSEC-03 | @mte_tagged annotation validation | unit | `cargo test hw_safety_pass::tests::mte -x` | Wave 0 |
| ADVSEC-04 | capability type qualifier compile-time checks | unit | `cargo test hw_safety_pass::tests::cheri -x` | Wave 0 |
| PRIVX-07 | encrypted<T> arithmetic operators in interpreter | unit | `cargo test interp::tests::he -x` | Wave 0 |
| PRIVX-07 | Type checker rejects encrypted+plaintext mixing | unit | `cargo test typeck::tests::encrypted -x` | Wave 0 |
| PRIVX-08 | @mpc annotation validates party count/threshold | unit | `cargo test mpc_pass -x` | Wave 0 |
| NET-13 | MeshNode.new/join/broadcast/dht_put/dht_get | unit | `cargo test stdlib::mesh -x` | Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test --lib {module_name} -x`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test`
- **Phase gate:** Full suite green before verification

### Wave 0 Gaps
- [ ] `src/zk_pass.rs` -- ZK annotation validation pass
- [ ] `src/enclave_pass.rs` -- Enclave annotation validation pass
- [ ] `src/hw_safety_pass.rs` -- ARM MTE + CHERI validation pass
- [ ] `src/he_pass.rs` -- Homomorphic encryption type flow pass (or integrated into typeck.rs)
- [ ] `src/mpc_pass.rs` -- MPC annotation validation pass
- [ ] `src/stdlib/mesh.rs` -- MeshNode stdlib module
- [ ] Tests in each new file + interpreter integration tests

## Plan Decomposition Guidance

### Plan 28-01: Zero-Knowledge Proof Circuit Compilation (ADVSEC-01)
- Parse `@zk(scheme: .groth16, curve: .bn254)` annotation
- ZkPass compiler pass: validate purity (no I/O, no side effects, no mutable globals)
- Error codes: E1500 (I/O in @zk), E1501 (mutable state in @zk), E1502 (invalid scheme)
- Interpreter: `ZkCircuit.prove(fn, inputs)` returns `Value::Struct { name: "ZkProof", ... }`
- Interpreter: `ZkCircuit.verify(proof)` returns `Value::Bool`
- Simulated proofs use BLAKE3 hash of inputs as "proof" bytes

### Plan 28-02: SGX/TDX Enclaves + ARM MTE + CHERI (ADVSEC-02, ADVSEC-03, ADVSEC-04)
- Parse `@enclave(platform: .sgx, min_tcb: "...")` annotation
- EnclavePass: validate no network/FS/print in enclave functions
- Error codes: E1600 (network in enclave), E1601 (FS in enclave), E1602 (invalid platform)
- Interpreter: `Enclave.attest(fn)` returns attestation struct, `Enclave.verify_quote(quote)` returns bool
- HwSafetyPass for MTE: validate @mte_tagged functions use safe allocation patterns
- HwSafetyPass for CHERI: validate `capability` type qualifier -- no pointer arithmetic, no casting
- Error codes: E1700 (unsafe MTE pattern), E1701 (capability violation), E1702 (pointer forge attempt)

### Plan 28-03: Homomorphic Encryption + MPC (PRIVX-07, PRIVX-08)
- Add `encrypted<T>` as recognized generic type in typeck.rs (like Result<T>, Option<T>)
- Type checker: reject encrypted + plaintext arithmetic mixing
- Interpreter: handle `encrypted` wrapper in BinOp with simulated arithmetic
- `FheKey.generate()`, `.encrypt()`, `.decrypt()` builtins
- Parse `@mpc(parties: N, threshold: T, protocol: .shamir)` annotation
- MpcPass: validate threshold <= parties, reject non-encrypted args
- Interpreter: `MpcSession.create()`, `.contribute()`, `.compute()` builtins
- Error codes for HE: integrated into typeck (type mismatch errors)
- Error codes for MPC: E1800 (threshold > parties), E1801 (non-encrypted MPC input)

### Plan 28-04: Mesh Networking (NET-13)
- New `src/stdlib/mesh.rs` module
- Register MeshNode in stdlib/mod.rs dispatch router
- MeshNode.new(), .join(), .broadcast(), .subscribe(), .peers()
- DHT operations: .dht_put(), .dht_get()
- GossipMessage struct type for subscription callbacks
- PeerInfo struct type for peer discovery results
- In-memory simulation using global HashMap/Vec registries (same as GrpcServer pattern)
- Tests: create nodes, broadcast messages, DHT put/get round-trip

## Open Questions

1. **encrypted<T> operator overloading depth**
   - What we know: Binary operators (Add, Sub, Mul) on encrypted values should return encrypted values
   - What's unclear: Should comparison operators (==, <, >) work on encrypted values? (FHE supports this but it's expensive)
   - Recommendation: Support arithmetic only (add, sub, mul). Comparisons on encrypted values produce encrypted<bool> but cannot be used in if/match conditions.

2. **CHERI capability type syntax**
   - What we know: Need a way to denote capability-qualified pointers
   - What's unclear: Should `capability` be a type qualifier (like `private`/`secret`) or a type wrapper?
   - Recommendation: Use type qualifier approach (TypeQualifier::Capability) for consistency with existing private/secret qualifiers.

3. **MeshNode persistence across function calls**
   - What we know: MeshNode needs mutable state (peer list, DHT entries)
   - What's unclear: How does a MeshNode survive across function boundaries in the interpreter?
   - Recommendation: Use global LazyLock HashMap pattern (same as GrpcServer, WebSocket, etc.)

## Sources

### Primary (HIGH confidence)
- Tallow compiler source code (src/ast.rs, src/sandbox_pass.rs, src/consttime_pass.rs, src/stdlib/net.rs) -- established patterns
- Project REQUIREMENTS.md -- exact requirement definitions for ADVSEC-01..04, PRIVX-07..08, NET-13
- Project STATE.md -- decisions from phases 18-27 establishing simulation patterns

### Secondary (MEDIUM confidence)
- [arkworks-rs/snark](https://github.com/arkworks-rs/snark) -- ZK-SNARK interface design (Groth16, Marlin)
- [zama-ai/tfhe-rs](https://github.com/zama-ai/tfhe-rs) -- TFHE-rs v1.0.0 API for FHE programming model
- [GaloisInc/swanky](https://github.com/GaloisInc/swanky) -- MPC library design patterns
- [libp2p/rust-libp2p](https://github.com/libp2p/rust-libp2p) -- Gossipsub + Kademlia DHT API design
- [CHERIoT Rust status](https://rust.cheriot.org/2026/02/15/status-update.html) -- CHERI capability model for Rust
- [ARM MTE documentation](https://developer.arm.com/documentation/108035/latest/) -- MTE programming model

### Tertiary (LOW confidence)
- ARM MTE + Rust compiler integration specifics -- no official Rust MTE support found, simulation-only approach confirmed
- CHERI + Rust production readiness -- preview release targeted end of 2025, still experimental

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- follows established Tallow project patterns exactly (annotation pass + interpreter simulation)
- Architecture: HIGH -- 27 prior phases establish the pattern; no deviation needed
- Pitfalls: MEDIUM -- encrypted<T> type integration is novel for this codebase; type checker changes need care
- Domain knowledge: MEDIUM -- ZK/FHE/MPC are deep topics but we're simulating, not implementing real crypto

**Research date:** 2026-03-07
**Valid until:** 2026-04-07 (stable -- simulation approach doesn't depend on external library versions)
