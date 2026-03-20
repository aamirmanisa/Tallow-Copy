# Phase 24: Supply Chain & Audit - Research

**Researched:** 2026-03-06
**Domain:** SBOM generation, reproducible builds, package signing, seccomp sandboxing, Merkle-tree audit logs, data lineage
**Confidence:** HIGH

## Summary

Phase 24 adds six supply chain security and audit capabilities to Tallow. The requirements split into two categories: (1) software supply chain integrity (SBOM generation, reproducible builds, package signatures with SLSA provenance) and (2) runtime security and data audit (seccomp-bpf sandboxing, hash-chained Merkle tree audit logs, data lineage tracking).

All six requirements can be implemented using Tallow's existing infrastructure patterns. SBOM generation is a CLI command that reads `Cargo.lock` and `tallow.lock` to produce CycloneDX JSON -- no external crate needed since the format is straightforward JSON. Reproducible builds require adding deterministic clang flags to the codegen pipeline. Package signatures use `ed25519-dalek` (already in deps) with SLSA provenance JSON. The `@sandbox` annotation follows the established annotation pattern (like `@legal`, `@agent_task`), emitting seccomp-bpf filters at runtime on Linux. Merkle tree audit logs extend the existing `tallow audit` infrastructure. Data lineage tracking adds a `Provenance` value wrapper in the interpreter.

**Primary recommendation:** Implement in three plans: (1) SBOM + reproducible builds (HARDEN-05, HARDEN-06), (2) package signing + SLSA provenance (HARDEN-07), (3) `@sandbox` + Merkle audit logs + data lineage (AUDIT-01, AUDIT-02, AUDIT-03).

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| HARDEN-05 | `tallow sbom` generates CycloneDX or SPDX bill of materials | CLI command parsing Cargo.lock + tallow.lock, emitting CycloneDX 1.6 JSON. No new crates -- hand-roll JSON from serde_json. |
| HARDEN-06 | Reproducible builds -- same source + same tallow version = byte-identical binary | Deterministic clang flags (`-Wdate-time`, `/Brepro`), stable IR emission order, no random hash seeds in codegen |
| HARDEN-07 | Package signatures via Sigstore/cosign with SLSA provenance attestation | Ed25519 signing (already have ed25519-dalek), in-toto Statement + SLSA Provenance predicate JSON, keyless mode deferred |
| AUDIT-01 | seccomp-bpf sandboxing via `@sandbox` annotation limiting syscalls per function (Linux only) | New annotation + compiler pass, runtime seccomp filter installation via libc syscalls. Windows: annotation validated but no-op. |
| AUDIT-02 | Tamper-evident logging -- hash-chained Merkle tree append-only audit logs | Extend existing audit infrastructure with BLAKE3 hash chaining and Merkle proof generation. No new crates. |
| AUDIT-03 | Data lineage tracking -- every value carries provenance chain | New `Value::Provenance` wrapper in interpreter tracking origin, transformations, handlers. Compiler pass validates lineage propagation. |
</phase_requirements>

## Standard Stack

### Core (No New Dependencies for Most Features)

| Component | Implementation | Purpose |
|-----------|---------------|---------|
| `src/sbom.rs` | New module | CycloneDX 1.6 SBOM generation from Cargo.lock + tallow.lock |
| `src/sandbox_pass.rs` | New compiler pass | `@sandbox` annotation validation, syscall allowlist verification |
| `src/sandbox_runtime.rs` | New module | seccomp-bpf filter generation and installation (Linux-only) |
| `src/merkle_audit.rs` | New module | Hash-chained Merkle tree audit log with append/verify/prove |
| `src/lineage_pass.rs` | New compiler pass | Data lineage propagation validation |
| `src/codegen.rs` | Extended | Deterministic IR emission, reproducible build flags |
| `src/main.rs` | Extended | `tallow sbom`, `tallow sign`, `tallow verify` CLI commands |
| `src/interp.rs` | Extended | `Value::Provenance` wrapper, lineage-aware operations |

### Supporting (Already in Cargo.toml)

| Library | Purpose | Already Available |
|---------|---------|-------------------|
| `serde_json` | CycloneDX JSON output, SLSA provenance JSON | Yes |
| `blake3` | Merkle tree hashing, content hashing for SBOM | Yes |
| `ed25519-dalek` | Package signing (Ed25519) | Yes |
| `chrono` | Timestamps for SBOM, audit logs, provenance | Yes |
| `sha2` | SHA-256 for SBOM artifact hashes | Yes |
| `semver` | Version parsing in SBOM components | Yes |
| `uuid` | Unique identifiers for provenance chains | Yes |

### Potential New Dependency

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| `libc` | 0.2 | seccomp syscall numbers + `prctl`/`seccomp` on Linux | Only if not already transitively available |

**Note:** `libc` is almost certainly already a transitive dependency (via tokio, rand, etc.). Check before adding.

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Hand-rolled CycloneDX JSON | `cyclonedx-bom` crate | Adds dependency; CycloneDX 1.6 JSON is simple enough to emit directly with serde_json |
| Hand-rolled seccomp BPF | `seccompiler` crate (rust-vmm) | Good crate but adds dependency; raw BPF programs via libc are ~100 lines for allowlist approach |
| Ed25519 signing | `sigstore-rs` crate | sigstore-rs is experimental (v0.11.0), massive dependency tree; Ed25519 is sufficient for v0.4, Sigstore keyless can be added later |
| Hand-rolled Merkle tree | `rs-merkle` crate | Adds dependency; append-only Merkle tree for audit logs is ~200 lines with BLAKE3 |

**Installation:** No new `cargo add` commands expected. All features implemented using existing dependencies.

## Architecture Patterns

### Recommended New Files Structure
```
src/
  sbom.rs              # CycloneDX SBOM generation
  sandbox_pass.rs      # @sandbox annotation compiler pass
  sandbox_runtime.rs   # seccomp-bpf filter (Linux), no-op (Windows)
  merkle_audit.rs      # Hash-chained Merkle tree audit log
  lineage_pass.rs      # Data lineage propagation compiler pass
```

### Pattern 1: SBOM Generation (tallow sbom)

**What:** CLI command that reads dependency lockfiles and produces CycloneDX 1.6 JSON.
**When to use:** `tallow sbom` command or as part of `tallow build --sbom`.

The SBOM must enumerate two dependency trees:
1. **Rust crate dependencies** -- parsed from `Cargo.lock` (the tallow compiler's own deps that get statically linked into the runtime)
2. **Tallow package dependencies** -- parsed from `tallow.lock` (the project's declared deps)

CycloneDX 1.6 JSON structure:
```json
{
  "bomFormat": "CycloneDX",
  "specVersion": "1.6",
  "version": 1,
  "metadata": {
    "timestamp": "2026-03-06T12:00:00Z",
    "tools": [{ "vendor": "tallow-lang", "name": "tallow", "version": "0.3.0" }],
    "component": { "type": "application", "name": "my-project", "version": "0.1.0" }
  },
  "components": [
    {
      "type": "library",
      "name": "serde_json",
      "version": "1.0.140",
      "purl": "pkg:cargo/serde_json@1.0.140",
      "hashes": [{ "alg": "SHA-256", "content": "abc123..." }]
    }
  ]
}
```

Key decisions:
- Use `pkg:cargo/` PURL for Rust crates, `pkg:tallow/` PURL for Tallow packages
- Parse `Cargo.lock` format (TOML with `[[package]]` entries)
- Hash values from lockfile checksums
- SPDX output is secondary -- CycloneDX is primary format

### Pattern 2: Reproducible Builds

**What:** Same source + same tallow version = byte-identical binary.
**Sources of non-determinism to eliminate:**

| Source | Fix |
|--------|-----|
| Timestamps in PE/COFF | Add `/Brepro` flag (Windows clang-cl) or `-Wl,/Brepro` |
| `__TIME__`/`__DATE__` macros | Not used in Tallow IR -- no fix needed |
| HashMap iteration order in codegen | Use `BTreeMap` or sort keys before emission |
| String constant ordering | Already deterministic (sequential in source order) |
| Debug info paths | Use `-fdebug-compilation-dir .` for relative paths |
| LLVM IR metadata IDs | Ensure sequential numbering (already the case) |
| Linker randomization | Use `-Wl,--no-rosegment` on Linux, `/Brepro` on Windows |

Implementation approach:
1. Audit `codegen.rs` for any `HashMap` iteration that affects output ordering -- replace with `BTreeMap` or sorted iteration
2. Add clang flags: `-Wdate-time`, `/Brepro` (Windows), `-fno-ident` (suppress compiler version comment)
3. Add `tallow build --reproducible` flag (or make it default)
4. Test: build twice, compare SHA-256 of output binaries

### Pattern 3: Package Signatures with SLSA Provenance

**What:** Published Tallow packages carry Ed25519 signatures and SLSA provenance attestation.

Signing flow:
```
tallow pkg publish
  1. Build package archive (.tar.zst)
  2. Compute SHA-256 of archive
  3. Sign hash with Ed25519 private key
  4. Generate SLSA provenance JSON (in-toto Statement)
  5. Sign provenance with same key
  6. Attach signature + provenance to package metadata
```

SLSA Provenance (in-toto Statement v1):
```json
{
  "_type": "https://in-toto.io/Statement/v1",
  "subject": [{
    "name": "my-package-0.1.0.tar.zst",
    "digest": { "sha256": "abc123..." }
  }],
  "predicateType": "https://slsa.dev/provenance/v1",
  "predicate": {
    "buildDefinition": {
      "buildType": "https://tallow-lang.org/TallowBuild/v1",
      "externalParameters": { "source": "...", "version": "0.1.0" },
      "internalParameters": { "tallow_version": "0.3.0" }
    },
    "runDetails": {
      "builder": { "id": "https://tallow-lang.org/builder/local" },
      "metadata": { "invocationId": "...", "startedOn": "...", "finishedOn": "..." }
    }
  }
}
```

Verification flow:
```
tallow pkg verify my-package
  1. Fetch package + signature + provenance
  2. Verify Ed25519 signature against known public key
  3. Verify provenance statement signature
  4. Validate provenance fields (builder, source, version)
```

Key decision: Use Ed25519 (already have `ed25519-dalek`) rather than full Sigstore/cosign. Sigstore keyless signing can be a future enhancement -- it requires OIDC integration and Fulcio CA, which is substantial complexity.

### Pattern 4: @sandbox Annotation + seccomp-bpf

**What:** Compile-time annotation that restricts a function's available syscalls at runtime.
**Platform:** Linux only via seccomp-bpf. Windows: annotation is validated but sandboxing is a no-op with a compile warning.

Annotation syntax (follows existing `@legal`/`@agent_task` pattern):
```nx
@sandbox(
    allow: [.read, .write, .open, .close, .mmap, .brk, .exit],
    deny_default: true
)
fn process_untrusted(data: Bytes) -> Result<String> {
    // Only allowed syscalls work here
}
```

Implementation approach:
1. **Compiler pass** (`sandbox_pass.rs`): Parse `@sandbox` annotation, validate syscall names, check for conflicts
2. **Runtime** (`sandbox_runtime.rs`): Before calling sandboxed function, install seccomp filter via `prctl(PR_SET_SECCOMP)` with `SECCOMP_MODE_FILTER`
3. **BPF program**: Generated as a static allowlist -- each syscall number gets a `BPF_JMP` instruction that allows it; default action is `SECCOMP_RET_KILL_PROCESS` or `SECCOMP_RET_ERRNO`

seccomp-bpf mechanics (Linux):
```c
// Pseudocode for BPF filter
struct sock_filter filter[] = {
    BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, nr)),
    BPF_JUMP(BPF_JMP | BPF_JEQ, __NR_read, 0, 1),
    BPF_STMT(BPF_RET, SECCOMP_RET_ALLOW),
    BPF_JUMP(BPF_JMP | BPF_JEQ, __NR_write, 0, 1),
    BPF_STMT(BPF_RET, SECCOMP_RET_ALLOW),
    // ... more allowed syscalls ...
    BPF_STMT(BPF_RET, SECCOMP_RET_KILL_PROCESS),  // default deny
};
```

For the interpreter: `@sandbox` is validated at compile time but not enforced at runtime (interpreter runs in-process, seccomp would restrict the interpreter itself).

For codegen: emit a call to a runtime function that installs the seccomp filter before calling the sandboxed function, and optionally removes it after (though seccomp filters are one-way on Linux -- they can only become more restrictive).

**Important:** seccomp filters cannot be removed once installed. The pattern must use `SECCOMP_SET_MODE_FILTER` with `SECCOMP_FILTER_FLAG_TSYNC` per-thread, or fork-exec to get a clean process after.

### Pattern 5: Merkle Tree Audit Logs

**What:** Hash-chained append-only audit log where each entry includes the hash of the previous entry, forming a Merkle tree for tamper detection.

Structure:
```
Entry 0: hash(data_0 || "GENESIS")
Entry 1: hash(data_1 || hash_0)
Entry 2: hash(data_2 || hash_1)
...
```

Plus a Merkle tree over all entries for efficient inclusion proofs:
```
        root
       /    \
    h01      h23
   /   \    /   \
  h0   h1  h2   h3
```

Implementation:
```rust
struct AuditLog {
    entries: Vec<AuditEntry>,
    hashes: Vec<[u8; 32]>,   // BLAKE3 hashes
    root: Option<[u8; 32]>,  // Merkle root
}

struct AuditEntry {
    timestamp: String,       // ISO 8601
    function: String,        // function name
    event_type: String,      // "data_access", "network_request", etc.
    metadata: serde_json::Value,
    prev_hash: [u8; 32],    // hash chain link
    entry_hash: [u8; 32],   // hash of this entry (includes prev_hash)
}
```

Verify integrity: walk the chain, recompute each hash, confirm match. Verify inclusion: standard Merkle proof (sibling hashes from leaf to root).

This extends the existing `tallow audit` command -- the current audit generates a report from `@legal` annotations. The Merkle log adds runtime tamper-evident storage.

### Pattern 6: Data Lineage Tracking

**What:** Every data value carries a provenance chain tracking origin, transformations, and handlers.

In the interpreter, add a `Value::Provenance` wrapper:
```rust
enum Value {
    // ... existing variants ...
    Provenance(Box<Value>, ProvenanceChain),
}

struct ProvenanceChain {
    origin: ProvenanceOrigin,
    transformations: Vec<ProvenanceTransform>,
}

enum ProvenanceOrigin {
    Literal { file: String, line: u32 },
    NetworkFetch { url: String, timestamp: String },
    FileRead { path: String, timestamp: String },
    DatabaseQuery { table: String, timestamp: String },
    UserInput { source: String },
}

struct ProvenanceTransform {
    function: String,
    timestamp: String,
    description: String,
}
```

Key behavior:
- `fetch()` automatically wraps result in `Provenance` with `NetworkFetch` origin
- `fs.read_file()` wraps result in `Provenance` with `FileRead` origin
- Any function processing provenance-tracked data appends to the transformation chain
- `value.provenance()` method returns the chain as a printable/inspectable value
- Compiler pass (`lineage_pass.rs`) validates that functions annotated with `@legal` properly propagate lineage

### Anti-Patterns to Avoid

- **Over-engineering Sigstore:** Do NOT implement full Sigstore keyless signing with OIDC/Fulcio. Use Ed25519 key-based signing for v0.4. Sigstore keyless is a future feature.
- **External Merkle tree crate:** The audit log Merkle tree is append-only with ~200 lines of code. Do not add a dependency for this.
- **seccomp on Windows:** Do NOT attempt Windows sandboxing equivalents (AppContainers, Job Objects). Mark `@sandbox` as Linux-only. On Windows, validate the annotation at compile time but emit a warning that sandboxing is not enforced.
- **Full SPDX support:** CycloneDX is the primary format. SPDX can be added later as an alternative output format.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Ed25519 signing | Custom signing | `ed25519-dalek` (already in deps) | Constant-time, audited implementation |
| BLAKE3 hashing | Custom hash | `blake3` (already in deps) | Fastest cryptographic hash, already in use |
| SHA-256 for SBOM | Custom hash | `sha2` (already in deps) | Standard, required for PURL hashes |
| TOML parsing (Cargo.lock) | Custom parser | `toml` (already in deps) | Already used for tallow.toml |
| JSON serialization | Custom JSON | `serde_json` (already in deps) | CycloneDX, SLSA provenance are JSON |

**Key insight:** Every library needed for this phase is already in `Cargo.toml`. Zero new dependencies expected.

## Common Pitfalls

### Pitfall 1: seccomp Filter Irreversibility
**What goes wrong:** seccomp filters cannot be removed once installed. If you install a restrictive filter, the entire process is restricted for the remainder of its lifetime.
**Why it happens:** Linux kernel design -- seccomp is a one-way ratchet for security.
**How to avoid:** Either (a) use thread-level sandboxing where the sandboxed function runs in a dedicated thread that exits after completion, or (b) use fork-exec to run sandboxed code in a subprocess. For Tallow codegen, emit a `fork()` + sandboxed execution pattern.
**Warning signs:** Tests hanging or crashing after seccomp installation because the test harness itself can't make syscalls.

### Pitfall 2: Non-Deterministic HashMap in Codegen
**What goes wrong:** `HashMap` in Rust has randomized iteration order. If codegen uses HashMap for anything that affects output ordering, builds will not be reproducible.
**Why it happens:** Rust's `HashMap` uses `RandomState` by default for DoS resistance.
**How to avoid:** Audit all `HashMap` usage in `codegen.rs`. Replace with `BTreeMap` or collect+sort before emission. Check `fn_signatures`, `string_constants`, `global_strings`, `struct_layouts`.
**Warning signs:** Binary hashes differ between builds even with same source and same flags.

### Pitfall 3: Timestamps Breaking Reproducibility
**What goes wrong:** PE/COFF headers contain build timestamps by default. Clang embeds them unless told not to.
**Why it happens:** Historical convention in PE format.
**How to avoid:** Add `/Brepro` flag on Windows, `-fno-ident` to suppress compiler version strings. Verify with `llvm-readobj --file-headers` that TimeDateStamp is zero.

### Pitfall 4: Provenance Chain Performance
**What goes wrong:** If every value carries provenance, the interpreter becomes significantly slower.
**Why it happens:** Wrapping every value in `Provenance` adds allocation and indirection.
**How to avoid:** Make provenance tracking opt-in: only values from network/file/database sources get provenance. Intermediate computations inherit provenance lazily. Add `--track-lineage` flag to enable/disable.
**Warning signs:** Interpreter benchmarks regressing more than 20%.

### Pitfall 5: Audit Log File Size
**What goes wrong:** Hash-chained audit logs grow unbounded if every operation is logged.
**Why it happens:** Fine-grained logging in production.
**How to avoid:** Log at function-call granularity (one entry per `@legal`-annotated function call), not at every value access. Add rotation/archival support. Default max log size configurable.

## Code Examples

### CycloneDX SBOM Component (serde_json)
```rust
// Source: CycloneDX 1.6 specification
fn sbom_component(name: &str, version: &str, hash: &str) -> serde_json::Value {
    serde_json::json!({
        "type": "library",
        "name": name,
        "version": version,
        "purl": format!("pkg:cargo/{name}@{version}"),
        "hashes": [{
            "alg": "SHA-256",
            "content": hash
        }]
    })
}
```

### Merkle Tree Append + Proof
```rust
// Source: Standard Merkle tree construction
fn append_entry(log: &mut AuditLog, data: &[u8]) {
    let prev_hash = log.hashes.last().copied().unwrap_or([0u8; 32]);
    let mut hasher = blake3::Hasher::new();
    hasher.update(data);
    hasher.update(&prev_hash);
    let entry_hash = *hasher.finalize().as_bytes();
    log.hashes.push(entry_hash);
    // Rebuild Merkle root (can be incremental for append-only)
}

fn verify_chain(log: &AuditLog) -> bool {
    for i in 1..log.hashes.len() {
        // Recompute hash[i] from data[i] + hash[i-1], compare
    }
    true
}
```

### seccomp BPF Filter (Linux)
```rust
// Source: Linux kernel seccomp documentation
#[cfg(target_os = "linux")]
fn install_seccomp_filter(allowed_syscalls: &[u32]) {
    use std::mem;
    // BPF_STMT and BPF_JUMP macros as struct sock_filter
    let mut filter = Vec::new();
    // Load syscall number
    filter.push(bpf_stmt(BPF_LD | BPF_W | BPF_ABS, 0)); // seccomp_data.nr
    // For each allowed syscall: JEQ -> ALLOW
    for &nr in allowed_syscalls {
        filter.push(bpf_jump(BPF_JMP | BPF_JEQ, nr, 0, 1));
        filter.push(bpf_stmt(BPF_RET, SECCOMP_RET_ALLOW));
    }
    // Default: kill
    filter.push(bpf_stmt(BPF_RET, SECCOMP_RET_KILL_PROCESS));
    // Install via prctl + seccomp syscall
}
```

### SLSA Provenance Statement
```rust
// Source: in-toto Statement v1 + SLSA Provenance v1
fn slsa_provenance(artifact_name: &str, sha256: &str, tallow_version: &str) -> serde_json::Value {
    serde_json::json!({
        "_type": "https://in-toto.io/Statement/v1",
        "subject": [{
            "name": artifact_name,
            "digest": { "sha256": sha256 }
        }],
        "predicateType": "https://slsa.dev/provenance/v1",
        "predicate": {
            "buildDefinition": {
                "buildType": "https://tallow-lang.org/TallowBuild/v1",
                "externalParameters": {},
                "internalParameters": { "tallow_version": tallow_version }
            },
            "runDetails": {
                "builder": { "id": "https://tallow-lang.org/builder/local" }
            }
        }
    })
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| No SBOM | CycloneDX 1.6 + SPDX | 2021+ (EU CRA mandate) | SBOM required for regulatory compliance |
| PGP key signing | Sigstore keyless + in-toto attestation | 2022-2024 | Keyless eliminates key management |
| Flat audit logs | Merkle tree hash chains | 2020+ (Certificate Transparency model) | Tamper-evident, efficient proofs |
| Manual data tracking | Automated provenance/lineage | 2023+ (SLSA, EU AI Act) | Required for compliance |
| seccomp-strict | seccomp-bpf (filter mode) | Linux 3.5 (2012) | Fine-grained syscall control |

**Current standards:**
- CycloneDX 1.6 is the latest spec (June 2024)
- SLSA v1.0 is the current framework version
- in-toto Attestation Framework v1 is current
- seccomp-bpf is mature and stable (10+ years in kernel)

## Open Questions

1. **seccomp in compiled binaries vs interpreter**
   - What we know: seccomp works in native binaries. The interpreter runs in-process.
   - What's unclear: Should `@sandbox` in interpreter mode attempt any sandboxing (thread isolation?), or just validate annotations?
   - Recommendation: Interpreter validates annotations only. Codegen emits real seccomp filters. Document the difference.

2. **Provenance chain serialization format**
   - What we know: Need a compact representation for provenance metadata.
   - What's unclear: JSON? Binary? Custom format?
   - Recommendation: JSON for human readability and tooling compatibility. Binary format can be a future optimization.

3. **Reproducible builds across platforms**
   - What we know: LLVM can produce deterministic output with right flags. Cross-compilation may introduce differences.
   - What's unclear: Can we guarantee byte-identical output across Windows/Linux/macOS for the same target?
   - Recommendation: Define "reproducible" as "same host OS + same tallow version + same source = identical binary". Cross-OS reproducibility is a non-goal for v0.4.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust `#[test]` + cargo test |
| Config file | `Cargo.toml` [dev-dependencies] with `insta` |
| Quick run command | `cargo test --lib -- supply_chain` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test` |

### Phase Requirements -> Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| HARDEN-05 | SBOM generation from Cargo.lock | unit | `cargo test --lib sbom -- --exact` | No -- Wave 0 |
| HARDEN-06 | Reproducible build (dual build + compare hash) | integration | `cargo test --test reproducible_build` | No -- Wave 0 |
| HARDEN-07 | Package signing + verification + SLSA provenance | unit | `cargo test --lib pkg_signing` | No -- Wave 0 |
| AUDIT-01 | @sandbox annotation parsing + seccomp filter generation | unit | `cargo test --lib sandbox` | No -- Wave 0 |
| AUDIT-02 | Merkle tree append + verify + prove | unit | `cargo test --lib merkle_audit` | No -- Wave 0 |
| AUDIT-03 | Data lineage provenance tracking in interpreter | integration | `cargo test --lib lineage` | No -- Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test --lib -- supply_chain sandbox merkle lineage sbom`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] `src/sbom.rs` -- SBOM generation module + tests
- [ ] `src/sandbox_pass.rs` -- @sandbox compiler pass + tests
- [ ] `src/sandbox_runtime.rs` -- seccomp filter generation + tests
- [ ] `src/merkle_audit.rs` -- Merkle tree audit log + tests
- [ ] `src/lineage_pass.rs` -- data lineage compiler pass + tests
- [ ] `tests/reproducible_build.rs` -- integration test for HARDEN-06

## Sources

### Primary (HIGH confidence)
- CycloneDX 1.6 specification -- JSON schema for SBOM format
- SLSA v1.0 specification (slsa.dev) -- provenance model and attestation format
- in-toto Attestation Framework v1 (github.com/in-toto/attestation) -- envelope + statement format
- LLVM deterministic builds blog (blog.llvm.org) -- clang flags for reproducibility
- Linux kernel seccomp-bpf documentation -- BPF filter format and installation

### Secondary (MEDIUM confidence)
- [CycloneDX Rust Cargo plugin](https://github.com/CycloneDX/cyclonedx-rust-cargo) -- reference for Cargo.lock parsing patterns
- [sigstore-rs](https://github.com/sigstore/sigstore-rs) -- v0.11.0, experimental, reference for Sigstore integration patterns
- [seccompiler (rust-vmm)](https://github.com/rust-vmm/seccompiler) -- reference for BPF filter construction in Rust
- [rs-merkle](https://github.com/antouhou/rs-merkle) -- reference for Merkle tree implementation patterns
- [cargo-sbom](https://docs.rs/crate/cargo-sbom/latest) -- CycloneDX + SPDX output reference

### Tertiary (LOW confidence)
- Rust reproducible builds tracking issue (#34902) -- work is ongoing, not fully resolved upstream

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- all deps already in Cargo.toml, patterns well-established
- Architecture: HIGH -- follows existing annotation/pass/interpreter extension patterns
- Pitfalls: HIGH -- seccomp irreversibility and HashMap non-determinism are well-documented
- Reproducible builds: MEDIUM -- depends on LLVM/clang behavior, needs empirical validation
- seccomp on Windows: HIGH -- confirmed Linux-only, no-op on Windows

**Research date:** 2026-03-06
**Valid until:** 2026-04-06 (stable domain, 30 days)
