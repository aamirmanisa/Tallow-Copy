# Phase 35: Constant-Time IR & Verified Crypto - Research

**Researched:** 2026-03-17
**Domain:** Compiler-enforced constant-time execution, LLVM IR intrinsics, verified cryptography FFI
**Confidence:** HIGH

## Summary

Phase 35 extends Tallow's existing constant-time compiler pass (`consttime_pass.rs`, E1200-E1203/W1200) with three new capabilities: (1) LLVM IR-level branch elimination for secret-dependent operations using `select` instructions instead of `br` (analogous to LLVM's new `llvm.ct.select` intrinsic), (2) compile-time detection of KyberSlash-class division/modulo operations on secret values, and (3) HACL\* FFI bindings providing formally verified implementations of core crypto primitives.

The existing `ConstTimePass` already performs AST-level taint tracking and rejects secret-dependent branches, matches, loops, and memory accesses. Phase 35 goes deeper: it transforms the codegen output to eliminate branches on secret types, adds division/modulo detection to the AST pass, and provides a verified crypto backend via HACL\* C FFI.

**Primary recommendation:** Extend the existing `consttime_pass.rs` with division/modulo detection (E1204), add a codegen-level CT transformation that replaces `br` with `select` for `@constant_time` functions, and integrate HACL\* via the `hacl` crate (0.0.2) or direct C FFI for verified algorithm implementations.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| CTIR-01 | Secret-dependent branches eliminated via `__builtin_ct_select` at LLVM IR level | Codegen already uses `select i1` extensively; extend `emit_if` to emit `select` instead of `br` when function has `@constant_time` annotation. LLVM 22 adds native `llvm.ct.select` but we can emit equivalent branchless patterns now. |
| CTIR-02 | HACL\* FFI bindings provide verified implementations | `hacl` crate (0.0.2) provides Rust FFI to verified C code for Curve25519, Ed25519, AES-GCM, ChaCha20-Poly1305, SHA-2/3, HMAC, HKDF, BLAKE2. Alternatively, `libcrux` provides verified ML-KEM with CT guarantees. |
| CTIR-03 | IR-level timing verification pass detects non-constant-time patterns on secret types | Extend existing `ConstTimePass` to also walk codegen output (LLVM IR text) checking for `br` instructions whose condition depends on secret-typed values. Alternatively, add IR-level audit after codegen. |
| CTIR-04 | KyberSlash-class division-on-secret attacks caught at compile time | Add `BinaryOp::Div` and `BinaryOp::Mod` to `check_expr` in `consttime_pass.rs` — if either operand is tainted, emit E1204. Currently missing entirely. |
| CTIR-05 | `@constant_time` annotation enforces CT semantics with compiler guarantee | Annotation already parsed and checked in `consttime_pass.rs`. Extend to trigger codegen transformation (branchless emission) and post-codegen IR verification. |
</phase_requirements>

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| hacl (crate) | 0.0.2 | Verified crypto FFI bindings | F\*-verified C code for Curve25519, Ed25519, AES-GCM, ChaCha20, SHA-2/3, HMAC, HKDF |
| hacl-sys (crate) | 0.0.2 | Raw C FFI to HACL\* | Thin layer, build.rs compiles verified C sources |
| libcrux-ml-kem | 0.0.2-beta.2 | Verified ML-KEM (Kyber) | hax-verified Rust, CT-checked with libcrux-secrets |
| subtle | 2.6.1 | CT primitives for Rust | Choice type, ConditionallySelectable, industry-standard CT building blocks |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| libcrux-secrets | latest | Secret integer types | Compile-time secret independence checking |
| cc | 1.0 | C compilation in build.rs | Needed if compiling HACL\* C sources directly |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| hacl crate | Direct C FFI to HACL\* sources | More control but larger build complexity |
| libcrux-ml-kem | pqcrypto-kyber | pqcrypto wraps reference C code (had KyberSlash); libcrux is verified |
| Post-codegen IR scan | LLVM pass plugin | True LLVM pass is more rigorous but massive complexity; IR text scan sufficient for Phase 35 |

**Installation:**
```bash
cargo add hacl subtle
# Or for simulated approach (Tallow pattern):
# Integrate HACL* dispatch in interpreter, FFI stubs in codegen
```

## Architecture Patterns

### Recommended Project Structure
```
src/
├── consttime_pass.rs      # Extended: +E1204 (div/mod), +IR verification helper
├── codegen.rs             # Extended: branchless emit_if for @constant_time fns
├── stdlib/crypto.rs       # Extended: hacl_* dispatch entries for verified impls
└── interp.rs              # Extended: crypto.hacl_* sentinel dispatch
```

### Pattern 1: Codegen CT Branch Elimination
**What:** When emitting LLVM IR for `if/else` inside `@constant_time` functions, replace the `br i1 cond, label %then, label %else` pattern with `select i1 cond, <type> then_val, <type> else_val`.
**When to use:** Any function annotated `@constant_time` or containing secret-typed parameters.
**Example:**
```llvm
; BEFORE (standard emit_if):
br i1 %cond, label %if.then, label %if.else
if.then:
  ; compute a
  br label %if.merge
if.else:
  ; compute b
  br label %if.merge
if.merge:
  %result = phi i64 [ %a, %if.then ], [ %b, %if.else ]

; AFTER (CT select):
%a = ; compute true path value
%b = ; compute false path value
%result = select i1 %cond, i64 %a, i64 %b
```

### Pattern 2: KyberSlash Division Detection (E1204)
**What:** In `check_expr`, match `ExprKind::Binary { op: BinaryOp::Div | BinaryOp::Mod, left, right }` and check if either operand is tainted.
**When to use:** Always active in `ConstTimePass` when function handles secret types.
**Example:**
```rust
ExprKind::Binary { op, left, right } => {
    if matches!(op, BinaryOp::Div | BinaryOp::Mod) {
        if Self::expr_references_tainted(left, tainted)
            || Self::expr_references_tainted(right, tainted)
        {
            self.diags.push(Diagnostic::error(
                "E1204",
                format!("secret-dependent division/modulo in `{fn_name}` (KyberSlash-class vulnerability)"),
                expr.span,
            ));
        }
    }
    // ... existing binary check
}
```

### Pattern 3: HACL\* Simulated FFI (Tallow Pattern)
**What:** Following Phase 29's established pattern, add `crypto.hacl_*` sentinels in the interpreter that dispatch to real HACL\* Rust bindings where available, simulated (BLAKE3-based) where not.
**When to use:** For all HACL\*-verified algorithm access from Tallow programs.
**Example:**
```rust
// In stdlib/crypto.rs dispatch:
"hacl_chacha20_encrypt" => Some(hacl_chacha20_encrypt(&args)),
"hacl_aes_gcm_encrypt" => Some(hacl_aes_gcm_encrypt(&args)),
"hacl_curve25519_scalarmult" => Some(hacl_curve25519_scalarmult(&args)),
"hacl_ed25519_sign" => Some(hacl_ed25519_sign(&args)),
"hacl_sha256" => Some(hacl_sha256(&args)),
"hacl_sha3_256" => Some(hacl_sha3_256(&args)),
"hacl_hkdf_expand" => Some(hacl_hkdf_expand(&args)),
"hacl_poly1305_mac" => Some(hacl_poly1305_mac(&args)),
```

### Pattern 4: Post-Codegen IR Verification
**What:** After LLVM IR text is generated for `@constant_time` functions, scan the IR text for `br i1` instructions that shouldn't exist. Report warnings if branchless transformation was incomplete.
**When to use:** As a verification step in the codegen pipeline, after emit_function completes.

### Anti-Patterns to Avoid
- **Depending on LLVM 22's `llvm.ct.select`:** Not available in current LLVM 18/19. Use the `select i1` instruction which is already well-supported and achieves the same branchless semantics.
- **Replacing ALL branches with selects:** Only do this for functions marked `@constant_time` or those with secret parameters. Normal code should keep branches for performance.
- **Trusting LLVM optimizer won't break selects:** While `select` is generally preserved, add `-O0` or `optnone` attribute for `@constant_time` functions as belt-and-suspenders.
- **Hand-rolling crypto implementations:** Always prefer HACL\*/libcrux verified code over custom implementations.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Constant-time comparison | Custom byte-by-byte XOR loop | `subtle::ConstantTimeEq` / HACL\* `Lib_Memzero0_memcmp` | Off-by-one errors, compiler may optimize away |
| CT conditional select | Bitmask arithmetic in Rust | LLVM `select i1` instruction / `subtle::ConditionallySelectable` | Compiler can recognize and revert to branches |
| AES-GCM implementation | Custom AES + GCM mode | HACL\* `EverCrypt_AEAD_encrypt` | Side-channel-free verification requires formal methods |
| Curve25519 scalar multiplication | Custom Montgomery ladder | HACL\* `Hacl_Curve25519_51_scalarmult` | Formally verified for CT + correctness |
| KEM decapsulation | Barrett reduction with division | libcrux-ml-kem (KyberSlash-free) | Division timing is platform-dependent; only formal verification catches all cases |

**Key insight:** Constant-time code is the hardest category of code to write correctly because the threat model includes the compiler itself. Formal verification (HACL\*, libcrux) is the only reliable defense for algorithm implementations.

## Common Pitfalls

### Pitfall 1: Compiler Undoing Constant-Time Code
**What goes wrong:** Optimizing compilers recognize branchless patterns and "helpfully" convert them back to branches for better branch prediction.
**Why it happens:** LLVM's optimization passes (SROA, SimplifyCFG, InstCombine) transform code for speed, not security. A `select` can be split into a branch if the optimizer thinks it improves throughput.
**How to avoid:** Use `optnone` attribute on `@constant_time` functions, or emit the LLVM function with `noinline optnone` attributes. Verify post-optimization IR.
**Warning signs:** Tests pass but `llvm-objdump` shows `cmov` replaced by `jne/je` in release builds.

### Pitfall 2: Division Timing Varies by Operand
**What goes wrong:** Integer division (`sdiv`/`udiv`) on most CPUs takes variable time depending on the dividend and divisor values. On ARM Cortex-A7, division timing leaks the secret operand.
**Why it happens:** Hardware division units use early-termination optimized algorithms. This is the exact KyberSlash vulnerability.
**How to avoid:** Reject `BinaryOp::Div` and `BinaryOp::Mod` on secret-tainted operands at compile time (E1204). Provide constant-time alternatives: Barrett reduction, Montgomery multiplication.
**Warning signs:** Crypto code using `%` or `/` on values derived from secret keys.

### Pitfall 3: Memory Access Patterns Leaking Secrets
**What goes wrong:** Table lookups indexed by secret values cause cache-timing side channels (AES T-table attacks).
**Why it happens:** CPU caches are shared; different cache lines have different access times.
**How to avoid:** E1203 already catches secret-dependent array indexing. HACL\* implementations avoid table lookups entirely (bitsliced AES, masked implementations).
**Warning signs:** `data[secret_byte]` patterns in crypto code.

### Pitfall 4: Taint Not Propagating Through Arithmetic
**What goes wrong:** `let x = secret + 1; if x > threshold { ... }` — the branch depends on the secret but `x` might not be tracked as tainted.
**Why it happens:** Taint propagation must follow through all arithmetic operations, not just direct assignment.
**How to avoid:** The existing `expr_references_tainted` handles `Binary` expressions recursively. Verify arithmetic propagation in test cases.
**Warning signs:** No E1200 on branches that clearly depend on transformed secret values.

### Pitfall 5: HACL\* C Code Build Complexity
**What goes wrong:** HACL\* requires compiling F\*-generated C code with specific flags and platform detection for SIMD paths (AVX2, NEON).
**Why it happens:** HACL\* is cross-compiled from F\* to C with multiple target-specific variants.
**How to avoid:** Use the `hacl` crate which handles build.rs complexity. Alternatively, for Tallow's simulated pattern, implement the HACL\* API shape with real crates (existing aes-gcm, chacha20poly1305, ed25519-dalek, etc.) for actual crypto, reserving HACL\* FFI for a future "verified mode."
**Warning signs:** Build failures on Windows due to missing HACL\* C dependencies.

## Code Examples

### CT Select in Codegen (Branchless If)
```rust
// In codegen.rs — modified emit_if for @constant_time functions
fn emit_if_ct(
    &mut self,
    condition: &Expr,
    then_block: &Block,
    else_branch: Option<&ElseBranch>,
) -> Result<LLValue, String> {
    // Evaluate condition
    let cond = self.emit_expr(condition)?;
    let cond_i1 = self.coerce_to_i1(&cond)?;

    // Evaluate BOTH paths (no branching)
    let then_val = self.emit_block_as_value(then_block)?;
    let else_val = if let Some(branch) = else_branch {
        match branch {
            ElseBranch::Block(b) => self.emit_block_as_value(b)?,
            ElseBranch::ElseIf(e) => self.emit_expr(e)?,
        }
    } else {
        LLValue::new("0".into(), LLType::I64)
    };

    // Branchless select
    let result = self.fresh_reg();
    self.emit_line(&format!(
        "{result} = select i1 {cond_i1}, {} {}, {} {}",
        then_val.ty.to_ir(), then_val.reg,
        else_val.ty.to_ir(), else_val.reg,
    ));
    Ok(LLValue::new(result, then_val.ty))
}
```

### KyberSlash Detection (E1204)
```rust
// In consttime_pass.rs — added to check_expr
ExprKind::Binary { op, left, right } => {
    // E1204: secret-dependent division/modulo (KyberSlash-class)
    if matches!(op, BinaryOp::Div | BinaryOp::Mod) {
        if Self::expr_references_tainted(left, tainted)
            || Self::expr_references_tainted(right, tainted)
        {
            self.diags.push(Diagnostic::error(
                "E1204",
                format!(
                    "secret-dependent division/modulo in function `{fn_name}` \
                     (KyberSlash-class timing vulnerability)"
                ),
                expr.span,
            ));
        }
    }
    self.check_expr(left, tainted, fn_name);
    self.check_expr(right, tainted, fn_name);
}
```

### HACL\* Dispatch Entry
```rust
// In stdlib/crypto.rs — HACL* verified implementations
"hacl_chacha20_encrypt" => {
    // Real: use chacha20poly1305 crate (already in deps)
    // Shape matches HACL* Hacl_Chacha20Poly1305_32_aead_encrypt
    let key = extract_bytes(&args, 0)?;
    let nonce = extract_bytes(&args, 1)?;
    let plaintext = extract_bytes(&args, 2)?;
    let aad = extract_bytes_or_empty(&args, 3);
    // ... encrypt using chacha20poly1305::XChaCha20Poly1305
}
```

### @constant_time Annotation Test
```nx
// Test: CT annotation prevents secret-dependent division
type SecretKey = secret Bytes

@constant_time
fn bad_reduction(key: SecretKey) -> i32 {
    let val = key.len()
    val / 3329    // E1204: KyberSlash-class vulnerability
}

@constant_time
fn good_reduction(key: SecretKey) -> i32 {
    let val = key.len()
    // Use Barrett reduction instead of division
    crypto.hacl_barrett_reduce(val, 3329)
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Inline asm value barriers | LLVM `llvm.ct.select` intrinsic | LLVM 22 (2025-12) | Compiler-native CT support, no asm needed |
| Reference Kyber with `/` | libcrux-ml-kem Barrett reduction | 2024-01 (KyberSlash disclosure) | All major PQC impls patched; division on secrets now recognized anti-pattern |
| `optnone` on entire functions | Fine-grained `select` preservation | LLVM 21-22 | Better performance for mixed CT/non-CT code |
| Ad-hoc CT testing (dudect) | Formal verification (HACL\*, hax) | 2023-2025 | Mathematical proof of CT, not statistical testing |
| Per-library CT workarounds | `subtle` crate as standard API | 2019+ (subtle 2.x) | Unified `Choice`/`ConditionallySelectable` across Rust crypto ecosystem |

**Deprecated/outdated:**
- Manual volatile barriers: Replaced by `llvm.ct.select` in LLVM 22+
- T-table AES: Replaced by AES-NI hardware and bitsliced implementations
- Reference Kyber C code: KyberSlash-vulnerable; use libcrux or patched pqcrystals

## Open Questions

1. **HACL\* crate build on Windows**
   - What we know: `hacl` crate (0.0.2) uses build.rs to compile C code; may need MSVC C compiler
   - What's unclear: Whether it builds cleanly on Windows with Git Bash/MSVC toolchain
   - Recommendation: Use simulated pattern (existing real crates) for Phase 35, with `hacl_*` API shape. Add real HACL\* FFI as optional feature flag.

2. **CT select for complex block bodies**
   - What we know: `select i1` works for simple value selection; complex blocks with side effects can't be converted to select
   - What's unclear: How to handle `@constant_time` functions with I/O or allocation in branches
   - Recommendation: Only transform simple value-producing if/else to select. Emit E1205 warning for complex CT blocks that can't be made branchless.

3. **LLVM optimization preserving selects**
   - What we know: LLVM can convert `select` back to branches in some optimization passes
   - What's unclear: Whether `optnone` attribute is sufficient or if we need custom LLVM pass
   - Recommendation: Add `optnone` attribute to `@constant_time` functions as initial implementation. Post-codegen IR scan as verification.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust built-in (`#[test]`) |
| Config file | Cargo.toml `[dev-dependencies]` |
| Quick run command | `cargo test consttime -- --test-threads=1` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test -- --test-threads=1` |

### Phase Requirements to Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| CTIR-01 | CT select in codegen replaces branches | unit | `cargo test codegen::tests::ct_select -x` | No - Wave 0 |
| CTIR-02 | HACL\* FFI dispatch works | unit | `cargo test stdlib::crypto::tests::hacl -x` | No - Wave 0 |
| CTIR-03 | IR verification detects non-CT patterns | unit | `cargo test consttime::tests::ir_verify -x` | No - Wave 0 |
| CTIR-04 | Division on secrets triggers E1204 | unit | `cargo test consttime::tests::e1204 -x` | No - Wave 0 |
| CTIR-05 | @constant_time enforces CT semantics | unit | `cargo test consttime::tests::annotation -x` | Partial (existing W1200 test) |

### Sampling Rate
- **Per task commit:** `cargo test consttime codegen::tests::ct -- --test-threads=1`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test -- --test-threads=1`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] `src/consttime_pass.rs` tests for E1204 (div/mod detection)
- [ ] `src/codegen.rs` tests for CT select emission
- [ ] `src/stdlib/crypto.rs` tests for HACL\* dispatch entries
- [ ] Integration test: @constant_time function compiles to branchless IR

## Sources

### Primary (HIGH confidence)
- `src/consttime_pass.rs` — existing Tallow CT pass implementation (409 lines, 10 tests, E1200-E1203/W1200)
- `src/codegen.rs` — existing LLVM IR emitter (18K+ lines, already uses `select i1` extensively)
- Trail of Bits blog: LLVM constant-time support (llvm.ct.select intrinsic, LLVM 22)
- LLVM RFC: Constant-Time Coding Support (discourse.llvm.org)

### Secondary (MEDIUM confidence)
- KyberSlash papers (eprint.iacr.org/2024/1049): poly_tomsg division vulnerability, Cortex-A7/M4 exploitation
- libcrux/Cryspen: Verified ML-KEM with hax toolchain, CT-checked via libcrux-secrets
- subtle crate 2.6.1: Industry-standard Choice/ConditionallySelectable for Rust crypto
- CT-LLVM (eprint.iacr.org/2025/338): Automatic large-scale CT analysis tool

### Tertiary (LOW confidence)
- hacl crate 0.0.2: Version may be stale; Windows build status unclear
- LLVM 22 timeline: Trail of Bits blog says LLVM 22 but actual release date uncertain

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - existing crates well-known, HACL\* established project
- Architecture: HIGH - extends existing consttime_pass.rs and codegen.rs with proven patterns
- Pitfalls: HIGH - KyberSlash well-documented, compiler CT issues extensively studied
- HACL\* FFI: MEDIUM - may use simulated pattern (existing real crates) instead of raw HACL\* C FFI due to Windows build complexity

**Research date:** 2026-03-17
**Valid until:** 2026-04-17 (stable domain, LLVM CT support is new but well-documented)
