# Phase 42: Container & Cloud Security - Research

**Researched:** 2026-03-17
**Domain:** Infrastructure-as-Code type safety, container security, seccomp BPF emission, IAM policy analysis, eBPF compilation
**Confidence:** MEDIUM-HIGH

## Summary

Phase 42 adds compile-time and runtime infrastructure for cloud-native security: an IaC type system that validates Kubernetes RBAC policies, a `@sandboxed` annotation that emits seccomp BPF profiles, container image hash verification tied to Phase 36's supply chain signing, IAM policy types that detect privilege escalation paths via graph analysis, and an eBPF security policy compilation target.

This phase builds on Tallow's established annotation-based compiler pass architecture (23 existing passes). The `@sandboxed` annotation extends the existing `@sandbox` pass (E11xx) from Phase 24, which already validates syscall allow-lists at compile time but does NOT emit actual seccomp-bpf bytecode. The new `@sandboxed` annotation will both validate AND emit real BPF filter programs. Container image verification leverages the existing `signing.rs` (Ed25519 + SLSA provenance) and `sbom.rs` infrastructure. eBPF compilation is the most novel piece -- it requires emitting eBPF bytecode from Tallow source, a fundamentally different compilation target from LLVM IR.

**Primary recommendation:** Implement as three plans: (1) IaC type system with K8s RBAC/IAM policy types and compile-time validation, (2) @sandboxed annotation with real seccomp BPF bytecode emission, (3) container image hash verification and eBPF security policy compilation. Use the established `__module_` sentinel pattern for runtime types and annotation-pass pattern for compile-time checks.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| CLOUD-01 | `IacScanner.check(path, framework)` -- IaC scanning for Terraform/CloudFormation/Pulumi misconfigurations | IaC type system with static policy tables; K8s manifest parsing via YAML-like struct matching |
| CLOUD-02 | `CloudPolicy.enforce(provider, rules)` -- cloud policy enforcement across AWS/Azure/GCP with drift detection | Policy types with provider-specific rule tables; drift = hash comparison of last-known vs current state |
| CLOUD-03 | `IdentityAudit.analyze(provider)` -- IAM audit with privilege escalation path detection and least-privilege recommendations | Graph-based IAM analysis: nodes=principals, edges=permissions; detect escalation via transitive closure |
| CLOUD-04 | `StorageScan.check(bucket)` -- cloud storage audit (public access, encryption, versioning, logging) | Static policy checklist validation against bucket configuration struct fields |
| CLOUD-05 | `ServiceMesh.verify(config)` -- service mesh security validation (mTLS, authz policies, traffic encryption) | Struct-based config validation with boolean checks for mTLS, encryption, authz presence |
| CLOUD-06 | `CloudTrail.analyze(logs)` -- cloud audit log analysis with anomaly detection and compliance reporting | Log struct parsing with statistical anomaly detection (z-score) and compliance rule matching |
</phase_requirements>

## Standard Stack

### Core

These are implemented within the Tallow compiler/interpreter -- no external crates needed for the type system and compiler passes. The runtime types use the established `Value::Struct` + `__module_` sentinel pattern.

| Component | Location | Purpose | Why Standard |
|-----------|----------|---------|--------------|
| Annotation pass | `src/cloud_pass.rs` (new) | Validate @sandboxed annotation | Follows sandbox_pass.rs / ai_act_pass.rs pattern |
| IaC types | `src/interp.rs` (module sentinels) | IacScanner, CloudPolicy, etc. | Follows DoraCitIncident/MpcSession pattern |
| Seccomp BPF emission | `src/interp.rs` or new `src/seccomp.rs` | Generate real seccomp-bpf bytecode | Minimal struct-based BPF program builder |
| eBPF bytecode | `src/ebpf.rs` (new) | Emit eBPF ELF objects from Tallow source | Custom bytecode emitter for eBPF instruction set |

### Supporting

| Library | Purpose | When to Use |
|---------|---------|-------------|
| `serde_json` (existing) | JSON parsing for K8s manifests, IAM policies, CloudTrail logs | Already in Cargo.toml |
| `blake3` (existing) | Image hash verification, drift detection hashing | Already in Cargo.toml |
| `sha2` (existing) | Container image digest verification (OCI uses SHA-256) | Already in Cargo.toml |
| `toml` (existing) | Parsing IaC configuration files | Already in Cargo.toml |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Custom BPF emitter | `libseccomp` crate | External dep vs self-contained; seccomp-bpf is a simple bytecode format (8 bytes/instruction) -- hand-rolling is practical |
| Custom eBPF emitter | `libbpf-rs` crate | Real eBPF loading needs kernel headers; simulation is appropriate for compile-time policy definition |
| YAML parser for K8s | `serde_yaml` crate | Not needed -- K8s manifests can be represented as Tallow structs with compile-time validation |

**No new Cargo dependencies required.** All functionality builds on existing crates.

## Architecture Patterns

### Recommended Structure

```
src/
├── cloud_pass.rs          # @sandboxed annotation validation (E19xx error codes)
├── seccomp.rs             # Seccomp BPF bytecode generation
├── ebpf.rs                # eBPF instruction encoding and ELF emission
├── interp.rs              # Module sentinels + call_function dispatch for 6 new types
└── main.rs                # @sandboxed pass registration + tallow audit --cloud
```

### Pattern 1: Module Sentinel Registration

**What:** Each cloud security type (IacScanner, CloudPolicy, IdentityAudit, StorageScan, ServiceMesh, CloudTrail) registers as a module sentinel in the interpreter.

**When to use:** All 6 CLOUD-xx requirements need runtime callable types.

**Example (following DoraCitIncident pattern):**
```rust
// In interp.rs Ident handler (line ~1297)
"IacScanner" => Ok(Value::String("__module_IacScanner__".to_string())),
"CloudPolicy" => Ok(Value::String("__module_CloudPolicy__".to_string())),
"IdentityAudit" => Ok(Value::String("__module_IdentityAudit__".to_string())),
"StorageScan" => Ok(Value::String("__module_StorageScan__".to_string())),
"ServiceMesh" => Ok(Value::String("__module_ServiceMesh__".to_string())),
"CloudTrail" => Ok(Value::String("__module_CloudTrail__".to_string())),
"SeccompProfile" => Ok(Value::String("__module_SeccompProfile__".to_string())),
"EbpfPolicy" => Ok(Value::String("__module_EbpfPolicy__".to_string())),

// In call_function dispatch:
"IacScanner.check" => { /* parse path, validate against policy tables */ }
```

### Pattern 2: Annotation Compiler Pass

**What:** `@sandboxed` annotation validated at compile time, similar to existing `@sandbox` but focused on automatic seccomp profile emission.

**When to use:** CLOUD-01 success criterion #2 (seccomp emission).

**Example (following sandbox_pass.rs two-phase pattern):**
```rust
pub struct CloudPass<'a> {
    program: &'a Program,
    pub diags: Diagnostics,
    sandboxed_fns: HashSet<String>,
}

// Phase 1: Collect @sandboxed annotations, validate syscall lists
// Phase 2: Cross-reference call graph for unsandboxed callers
// Output: SeccompProfile struct ready for BPF emission
```

### Pattern 3: Immutable-Update Types

**What:** Cloud types use functional update pattern (return new struct on mutation), following MpcSession/DoraCitIncident precedent.

**When to use:** All cloud types that have builder/configuration patterns.

### Pattern 4: Seccomp BPF Bytecode Emission

**What:** Generate actual seccomp-bpf filter programs as byte arrays.

**Details:** Seccomp-BPF uses classic BPF (not eBPF). Each instruction is 8 bytes:
```
struct sock_filter {
    __u16 code;    // BPF opcode
    __u8  jt;      // jump if true
    __u8  jf;      // jump if false
    __u32 k;       // generic multiuse field
}
```

A complete seccomp filter:
1. Load syscall number: `BPF_LD | BPF_W | BPF_ABS` at offset 0 (arch-dependent offset in seccomp_data)
2. For each allowed syscall: `BPF_JMP | BPF_JEQ | BPF_K` jumping to ALLOW
3. Default: `BPF_RET | BPF_K` with `SECCOMP_RET_KILL_PROCESS` or `SECCOMP_RET_ERRNO`
4. Allow: `BPF_RET | BPF_K` with `SECCOMP_RET_ALLOW`

This is fully simulatable without kernel interaction.

### Pattern 5: eBPF Instruction Encoding

**What:** Encode Tallow security policy functions into eBPF bytecode.

**Details:** eBPF instructions are 8 bytes (extended to 16 for wide immediates):
```
struct bpf_insn {
    __u8  code;     // opcode
    __u8  dst:4;    // destination register
    __u8  src:4;    // source register
    __s16 off;      // signed offset
    __s32 imm;      // signed immediate
}
```

eBPF has 11 registers (r0-r10), r10 is frame pointer. Programs return via r0. For security policies, the typical pattern is:
1. Read context fields (packet data, syscall args)
2. Compare against policy rules
3. Return allow/deny verdict

The Tallow approach: define security policy functions in Tallow syntax, compile to eBPF bytecode (ELF .o format), which can then be loaded via bpf() syscall.

### Anti-Patterns to Avoid

- **Live cloud API calls in tests:** All cloud types should be testable with mock data (struct construction), not live APIs. Follow Phase 22's mock-based testing pattern.
- **Syscall-number platform coupling:** Seccomp syscall numbers differ by architecture. Use an architecture dispatch table, not hardcoded numbers.
- **Full K8s API dependency:** Don't import kubernetes client libraries. K8s RBAC validation is about the policy structure, not API calls.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| SHA-256 image digest | Custom hash | `sha2::Sha256` (existing) | Already in deps, OCI standard |
| Ed25519 image signatures | Custom signing | `signing.rs` (existing) | Phase 24 already provides this |
| BPF instruction encoding | Complex assembler | Simple struct-based encoder | Classic BPF is only 10 opcodes -- trivial to encode correctly |
| SLSA provenance | Custom attestation format | `signing::generate_slsa_provenance` (existing) | Reuse Phase 24 infrastructure |
| JSON policy parsing | Custom parser | `serde_json` (existing) | Already available |

**Key insight:** The hard part is NOT the bytecode encoding (BPF/eBPF are simple instruction sets). The hard part is the policy semantics -- defining what RBAC rules, IAM permissions, and security policies mean and how to validate them statically.

## Common Pitfalls

### Pitfall 1: Seccomp Architecture Mismatch
**What goes wrong:** Seccomp syscall numbers are architecture-specific. x86-64 `read` is 0, but ARM64 `read` is 63.
**Why it happens:** Developers hardcode x86-64 syscall numbers.
**How to avoid:** Use a syscall-name-to-number table indexed by target architecture. The existing `VALID_SYSCALLS` in `sandbox_pass.rs` already uses names, not numbers. The BPF emission step resolves names to numbers per-architecture.
**Warning signs:** Tests pass on x86-64 but seccomp profiles kill processes on ARM.

### Pitfall 2: eBPF Verifier Rejection
**What goes wrong:** Generated eBPF bytecode is syntactically valid but rejected by the kernel verifier.
**Why it happens:** eBPF verifier enforces: no loops, bounded execution, valid register usage, no uninitialized reads, no out-of-bounds access.
**How to avoid:** The Tallow eBPF compiler should emit straight-line code with bounded comparisons only. No loop emission. Policy functions should map to if-else chains, not general-purpose code.
**Warning signs:** Programs compile but `bpf()` syscall returns EACCES.

### Pitfall 3: IAM Privilege Escalation is Graph-Complete
**What goes wrong:** Simple permission checks miss transitive escalation paths (e.g., user can assume role that can create admin user).
**Why it happens:** IAM policies are effectively a directed graph; escalation requires transitive closure analysis.
**How to avoid:** Model IAM as a directed graph. Principals are nodes. Permissions are edges. Escalation detection is reachability analysis from non-admin to admin nodes. Use BFS/DFS, not simple set intersection.
**Warning signs:** "No escalation found" on policies with known escalation paths.

### Pitfall 4: K8s RBAC Wildcard Semantics
**What goes wrong:** RBAC validation misses wildcard rules (`*` in resources/verbs/apiGroups).
**Why it happens:** RBAC wildcards interact with specific rules in non-obvious ways.
**How to avoid:** The IaC validator must expand wildcards before checking. A role with `resources: ["*"]` matches ALL resources including `secrets`.
**Warning signs:** Overly permissive RBAC passes validation.

### Pitfall 5: Container Image Hash Format
**What goes wrong:** Image references use `sha256:abc123` digest format but code compares raw hex strings.
**Why it happens:** OCI image digests include the algorithm prefix (`sha256:`); naive string comparison fails.
**How to avoid:** Parse image references into `(algorithm, hex_digest)` tuples. Always compare digests after normalization.
**Warning signs:** Verification fails on valid images, or passes on mismatched images.

## Code Examples

### K8s RBAC Policy Validation (Interpreter)
```rust
// IacScanner.check(path, framework: "kubernetes")
// Returns struct with violations array
"IacScanner.check" => {
    let path = args.get(0)...;
    let framework = args.get(1)...;

    // Parse RBAC policy struct
    // Check for: wildcard resources, cluster-admin binding to non-admin subjects,
    // secrets access without explicit need, privilege escalation verbs
    let mut violations = Vec::new();

    // Rule: ClusterRoleBinding to cluster-admin is HIGH severity
    // Rule: Role with resources: ["*"] is MEDIUM severity
    // Rule: Role with verbs: ["*"] is MEDIUM severity
    // Rule: Pod spec with securityContext.privileged: true is CRITICAL

    Ok(Value::Struct {
        name: "IacResult".to_string(),
        fields: vec![
            ("passed".to_string(), Value::Bool(violations.is_empty())),
            ("violations".to_string(), Value::Array(violations)),
            ("framework".to_string(), Value::String(framework)),
        ],
    })
}
```

### Seccomp BPF Emission
```rust
// SeccompProfile.generate(allowed_syscalls: [String]) -> Bytes
// Produces real BPF bytecode

const BPF_LD: u16 = 0x00;
const BPF_JMP: u16 = 0x05;
const BPF_RET: u16 = 0x06;
const BPF_W: u16 = 0x00;
const BPF_ABS: u16 = 0x20;
const BPF_JEQ: u16 = 0x10;
const BPF_K: u16 = 0x00;

const SECCOMP_RET_ALLOW: u32 = 0x7fff0000;
const SECCOMP_RET_KILL_PROCESS: u32 = 0x80000000;

struct BpfInsn { code: u16, jt: u8, jf: u8, k: u32 }

fn emit_seccomp_filter(allowed: &[u32]) -> Vec<u8> {
    let mut insns = Vec::new();
    let n = allowed.len();

    // Load syscall number
    insns.push(BpfInsn { code: BPF_LD | BPF_W | BPF_ABS, jt: 0, jf: 0, k: 0 });

    // For each allowed syscall, jump to ALLOW if match
    for (i, &nr) in allowed.iter().enumerate() {
        let jt = (n - i) as u8; // jump to ALLOW
        insns.push(BpfInsn { code: BPF_JMP | BPF_JEQ | BPF_K, jt, jf: 0, k: nr });
    }

    // Default: KILL
    insns.push(BpfInsn { code: BPF_RET | BPF_K, jt: 0, jf: 0, k: SECCOMP_RET_KILL_PROCESS });
    // ALLOW
    insns.push(BpfInsn { code: BPF_RET | BPF_K, jt: 0, jf: 0, k: SECCOMP_RET_ALLOW });

    // Serialize to bytes (8 bytes per instruction, little-endian)
    insns.iter().flat_map(|i| {
        let mut b = Vec::with_capacity(8);
        b.extend_from_slice(&i.code.to_le_bytes());
        b.push(i.jt);
        b.push(i.jf);
        b.extend_from_slice(&i.k.to_le_bytes());
        b
    }).collect()
}
```

### IAM Privilege Escalation Detection
```rust
// IdentityAudit.analyze(provider: "aws") -> AuditResult
// Graph-based escalation detection

struct IamGraph {
    principals: Vec<String>,
    edges: Vec<(usize, usize, String)>, // (from, to, permission)
}

fn detect_escalation(graph: &IamGraph, admin_nodes: &HashSet<usize>) -> Vec<String> {
    let mut paths = Vec::new();
    for start in 0..graph.principals.len() {
        if admin_nodes.contains(&start) { continue; }
        // BFS from non-admin to admin
        if let Some(path) = bfs_to_admin(graph, start, admin_nodes) {
            paths.push(format!(
                "{} -> {} via {}",
                graph.principals[start],
                graph.principals[*path.last().unwrap()],
                describe_path(&graph, &path)
            ));
        }
    }
    paths
}
```

### eBPF Security Policy
```rust
// EbpfPolicy.compile(policy_fn) -> Bytes
// Emits eBPF bytecode for kernel loading

const BPF_ALU64: u8 = 0x07;
const BPF_MOV: u8 = 0xb0;
const BPF_EXIT: u8 = 0x95;
const BPF_JEQ_IMM: u8 = 0x15;
const BPF_LDX_MEM: u8 = 0x61;

struct EbpfInsn {
    code: u8,
    dst_src: u8,  // dst:4 | src:4
    off: i16,
    imm: i32,
}

fn encode_ebpf_insn(insn: &EbpfInsn) -> [u8; 8] {
    let mut buf = [0u8; 8];
    buf[0] = insn.code;
    buf[1] = insn.dst_src;
    buf[2..4].copy_from_slice(&insn.off.to_le_bytes());
    buf[4..8].copy_from_slice(&insn.imm.to_le_bytes());
    buf
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Manual seccomp profiles | Auto-generated from binary analysis (e.g., `strace` + convert) | 2022-2024 | Tallow goes further: compile-time generation from annotation |
| OPA/Rego for K8s policies | Compile-time type validation | 2024-2025 | Tallow embeds policy validation in the language, not a sidecar |
| BPF filters via C + clang | Higher-level eBPF languages (Cilium, BCC) | 2020-present | Tallow adds type-safe eBPF compilation from its own syntax |
| IAM audit via manual review | Graph-based automated analysis (PMapper, Cloudsplaining) | 2020-present | Tallow integrates IAM graph analysis as a language primitive |
| Container scanning as CI step | Supply-chain verification at deploy time | 2023-present | Tallow's image hash verification is compile-time enforced |

**Deprecated/outdated:**
- Classic Docker `--cap-drop` without seccomp: replaced by seccomp profiles
- Pre-eBPF iptables for security: eBPF is the modern approach for kernel-level security
- Manual RBAC auditing: automated tools are standard practice

## Open Questions

1. **@sandboxed vs @sandbox naming**
   - What we know: `@sandbox` already exists (Phase 24, `sandbox_pass.rs`) with syscall validation
   - What's unclear: Should `@sandboxed` be a separate annotation or an extension of `@sandbox`?
   - Recommendation: Use `@sandboxed` as a new annotation (distinct from `@sandbox`) that includes BPF emission. The existing `@sandbox` is validation-only. `@sandboxed` = validation + emission. This avoids breaking existing code. Error codes: E19xx range.

2. **eBPF simulation depth**
   - What we know: Real eBPF loading requires Linux kernel 3.18+, root/CAP_BPF, and passes kernel verifier
   - What's unclear: How deep should Tallow's eBPF compilation go? Full ELF emission or bytecode-only?
   - Recommendation: Emit eBPF bytecode as byte arrays (like seccomp BPF). Full ELF wrapping is a future enhancement. The bytecode can be loaded via `bpf()` syscall by the user. Simulation in interpreter validates bytecode structure.

3. **Cloud provider coverage scope**
   - What we know: CLOUD-02 mentions AWS/Azure/GCP. Full API coverage is enormous.
   - What's unclear: How many provider-specific rules to include?
   - Recommendation: Implement provider-agnostic policy framework with a curated set of ~10-15 rules per provider covering the most critical misconfigurations (public S3 buckets, overpermissive IAM, unencrypted storage, missing MFA). Quality over quantity.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust #[test] + custom parse_and_check pattern |
| Config file | Cargo.toml (existing) |
| Quick run command | `cargo test cloud_pass --lib -- --test-threads=1` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test --lib` |

### Phase Requirements -> Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| CLOUD-01 | IacScanner.check validates K8s RBAC | unit | `cargo test iac_scanner --lib` | Wave 0 |
| CLOUD-02 | CloudPolicy.enforce detects misconfigurations | unit | `cargo test cloud_policy --lib` | Wave 0 |
| CLOUD-03 | IdentityAudit.analyze detects priv escalation | unit | `cargo test identity_audit --lib` | Wave 0 |
| CLOUD-04 | StorageScan.check audits bucket config | unit | `cargo test storage_scan --lib` | Wave 0 |
| CLOUD-05 | ServiceMesh.verify validates mTLS/authz | unit | `cargo test service_mesh --lib` | Wave 0 |
| CLOUD-06 | CloudTrail.analyze detects anomalies | unit | `cargo test cloud_trail --lib` | Wave 0 |
| N/A | @sandboxed annotation validates + emits BPF | unit | `cargo test cloud_pass --lib` | Wave 0 |
| N/A | eBPF bytecode encoding correctness | unit | `cargo test ebpf --lib` | Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test cloud_pass iac_scanner cloud_policy identity_audit --lib`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test --lib`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] `src/cloud_pass.rs` -- @sandboxed annotation validation (E19xx)
- [ ] `src/seccomp.rs` -- seccomp BPF bytecode generation
- [ ] `src/ebpf.rs` -- eBPF instruction encoding
- [ ] Tests in interp.rs for IacScanner/CloudPolicy/IdentityAudit/StorageScan/ServiceMesh/CloudTrail

## Implementation Guidance

### Error Code Range
Use **E19xx** for cloud security pass errors:
- E1900: unknown option in @sandboxed annotation
- E1901: @sandboxed on function with network calls but no allowed sockets
- E1902: duplicate @sandboxed annotation
- E1903: invalid seccomp action (must be .kill, .errno, .trace, .log, .allow)
- W1900: @sandboxed without explicit deny action (defaults to kill)
- W1901: overly permissive @sandboxed profile (>50 syscalls allowed)

### Module Registration Checklist
For each of the 8 new types (IacScanner, CloudPolicy, IdentityAudit, StorageScan, ServiceMesh, CloudTrail, SeccompProfile, EbpfPolicy):
1. Add `__module_` sentinel in interp.rs Ident handler
2. Add static method dispatch in call_function
3. Add instance method dispatch (if needed) in call_method
4. Add tests in interp.rs `#[cfg(test)]` module

### Plan Distribution (3 plans)
- **42-01**: IaC type system (IacScanner, CloudPolicy, IdentityAudit, StorageScan, ServiceMesh, CloudTrail) -- 6 runtime types with ~20 methods + `tallow audit --cloud` CLI command. Covers CLOUD-01 through CLOUD-06.
- **42-02**: @sandboxed annotation compiler pass (cloud_pass.rs) + seccomp BPF bytecode generation (seccomp.rs). Extends Phase 24's @sandbox with real bytecode emission.
- **42-03**: Container image hash verification (OCI digest comparison) + eBPF security policy compilation (ebpf.rs). Leverages signing.rs for image attestation.

## Sources

### Primary (HIGH confidence)
- Existing codebase: `src/sandbox_pass.rs` -- established @sandbox annotation pattern with 34 valid syscalls
- Existing codebase: `src/signing.rs` -- Ed25519 signing + SLSA provenance for container verification
- Existing codebase: `src/sbom.rs` -- CycloneDX/SPDX SBOM generation for image SBOM
- Existing codebase: `src/interp.rs` -- DoraCitIncident/MpcSession module sentinel pattern
- Existing codebase: `src/nis2_pass.rs` -- static policy table pattern (BSI TR-02102)
- Linux kernel source: `include/uapi/linux/bpf_common.h` -- classic BPF instruction format
- Linux kernel source: `include/uapi/linux/bpf.h` -- eBPF instruction format and program types

### Secondary (MEDIUM confidence)
- Seccomp-BPF instruction encoding is well-documented in Linux kernel docs and `man 2 seccomp`
- eBPF instruction set architecture documented in Linux kernel `Documentation/bpf/`
- K8s RBAC model documented in kubernetes.io/docs/reference/access-authn-authz/rbac/
- OCI image spec for digest format: opencontainers.org/distribution-spec

### Tertiary (LOW confidence)
- Web search unavailable during research -- IAM privilege escalation graph analysis patterns based on training data knowledge of tools like PMapper, Cloudsplaining, IAM Access Analyzer
- eBPF verifier constraints based on training data -- may have changed in kernel 6.x+

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - builds entirely on established Tallow patterns, no new deps
- Architecture: HIGH - annotation pass + module sentinel patterns proven across 23+ passes
- IaC/Cloud policy semantics: MEDIUM - policy rule tables based on well-known best practices but web verification unavailable
- Seccomp BPF emission: HIGH - classic BPF is a simple, stable instruction set
- eBPF compilation: MEDIUM - instruction encoding is stable but verifier constraints are complex
- IAM escalation analysis: MEDIUM - graph-based approach is standard but provider-specific rules need curation

**Research date:** 2026-03-17
**Valid until:** 2026-04-17 (30 days -- stable domain, kernel interfaces don't change frequently)
