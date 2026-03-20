# Phase 25: Security Compiler Passes - Research

**Researched:** 2026-03-06
**Domain:** Compiler passes (constant-time verification, contracts, property testing), privacy primitives (k-anonymity, synthetic data), regulatory compliance (EU AI Act)
**Confidence:** HIGH

## Summary

Phase 25 adds six distinct features to the Tallow compiler, spanning three categories: security compiler passes (constant-time verification, contracts, property-based testing), privacy primitives (k-anonymity, synthetic data generation), and regulatory compliance (EU AI Act classification). All six follow the proven two-phase collect+validate pattern used by every existing Tallow compiler pass.

The constant-time pass is the most technically novel -- it performs AST-level taint tracking of `secret` types through control flow, flagging any if/match/while/for/index expression that depends on a secret value. The contract annotations (`@requires`/`@ensures`/`@invariant`) are best implemented as runtime assertion injection during interpretation (no SMT solver needed). Property-based testing requires a random value generator per Tallow type, integrated into the existing `tallow test` runner. The k-anonymity and synthetic data features are stdlib method implementations in the interpreter. The EU AI Act annotation is a straightforward annotation validation pass.

**Primary recommendation:** Implement as three new compiler pass files (`src/ct_pass.rs`, `src/contract_pass.rs`, `src/ai_risk_pass.rs`), extend the interpreter for contracts/property-testing/anonymization, and extend the test runner for `@property` functions.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| SECPASS-01 | Constant-time pass rejects secret-dependent branches/memory access | ct_pass.rs with taint tracking through ExprKind tree |
| SECPASS-02 | @requires/@ensures/@invariant contract annotations | contract_pass.rs for validation + interp.rs assertion injection |
| SECPASS-03 | @property fn property-based testing in tallow test | Test runner extension + random value generators |
| PRIVX-03 | k-anonymity via data.anonymize(k: 5) | Interpreter method dispatch + generalization algorithm |
| PRIVX-04 | Dataset.synthesize(schema, n: 1000) | Interpreter static method + distribution sampling |
| PRIVX-06 | @ai_risk_level(.high) EU AI Act classification | ai_risk_pass.rs annotation validation |
</phase_requirements>

## Standard Stack

### Core (All Rust, no new dependencies)

| Component | File | Purpose | Why |
|-----------|------|---------|-----|
| ct_pass.rs | `src/ct_pass.rs` | Constant-time verification | New compiler pass following existing pattern |
| contract_pass.rs | `src/contract_pass.rs` | Contract annotation validation | New compiler pass |
| ai_risk_pass.rs | `src/ai_risk_pass.rs` | EU AI Act annotation validation | New compiler pass |
| interp.rs extensions | `src/interp.rs` | Contract runtime, anonymize, synthesize, property test | Interpreter method dispatch |
| main.rs extensions | `src/main.rs` | Property test runner integration | Test runner |

### Supporting

| Library | Already Present | Purpose | When to Use |
|---------|----------------|---------|-------------|
| rand (std) | Yes (via existing deps) | Random value generation for property tests | Property-based testing |
| No new crates needed | - | All features implementable with existing deps | - |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| AST-level CT analysis | LLVM-level CT (like Trail of Bits) | LLVM-level catches compiler-introduced branches but requires LLVM pass; AST-level is practical for Tallow's current stage and catches developer-authored timing leaks |
| Runtime contract assertions | SMT solver (Z3) | Z3 gives true compile-time verification but adds massive dependency; runtime assertions are pragmatic and match Eiffel/Rust `contracts` crate approach |
| Custom property gen | proptest crate | proptest is Rust-only; Tallow needs generators for Tallow types interpreted at runtime |

## Architecture Patterns

### Proven Pass Structure (from existing codebase)

Every Tallow compiler pass follows this exact pattern:

```rust
pub struct XxxPass<'a> {
    program: &'a Program,
    env: &'a TypeEnv,         // optional, some passes don't need it
    pub diags: Diagnostics,
    // pass-specific state (HashMaps, HashSets)
}

impl<'a> XxxPass<'a> {
    pub fn new(program: &'a Program, env: &'a TypeEnv) -> Self { ... }

    pub fn check(mut self) -> Diagnostics {
        // Phase 1: Collect annotations/metadata
        for item in &self.program.items {
            match item {
                Item::Fn(f) => self.collect_fn(f),
                Item::Impl(imp) => { for m in &imp.methods { self.collect_fn(m); } }
                _ => {}
            }
        }
        // Phase 2: Validate bodies against collected metadata
        for item in &self.program.items {
            match item {
                Item::Fn(f) => self.validate_fn(f),
                Item::Impl(imp) => { for m in &imp.methods { self.validate_fn(m); } }
                _ => {}
            }
        }
        self.diags
    }
}
```

### Pass Registration in main.rs

```rust
// In the check/build/run command handler (around line 369-429):
use tallow::ct_pass::ConstantTimePass;
use tallow::contract_pass::ContractPass;
use tallow::ai_risk_pass::AiRiskPass;

let ct_diags = ConstantTimePass::new(&program, &env).check();
let contract_diags = ContractPass::new(&program, &env).check();
let ai_risk_diags = AiRiskPass::new(&program, &env).check();
diags.extend(ct_diags);
diags.extend(contract_diags);
diags.extend(ai_risk_diags);
```

### Error Code Ranges

| Pass | Error Codes | Warning Codes |
|------|-------------|---------------|
| Constant-time | E1300-E1309 | W1300-W1309 |
| Contracts | E1400-E1409 | W1400-W1409 |
| AI Risk | E1500-E1509 | W1500-W1509 |

Existing ranges used: E01xx(legal), E02xx(privacy), E03xx(agent), E04xx(browser), E06xx(agent safety), E07xx(trust), E08xx(constitutions), E09xx(opsec), E0950(scanner), E10xx(identity), E11xx(sandbox), W12xx(lineage). Ranges E13xx-E15xx are free.

### Recommended File Structure

```
src/
  ct_pass.rs           # SECPASS-01: Constant-time verification
  contract_pass.rs     # SECPASS-02: @requires/@ensures/@invariant
  ai_risk_pass.rs      # PRIVX-06: @ai_risk_level EU AI Act
  interp.rs            # Extended: contract runtime, anonymize, synthesize
  main.rs              # Extended: property test runner, pass registration
  lib.rs               # Extended: pub mod ct_pass, contract_pass, ai_risk_pass
```

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| SMT solver for contracts | Custom theorem prover | Runtime assertions (inject assert stmts) | Full verification is PhD-level work; runtime checks are pragmatic and match Eiffel/D/Rust contracts |
| Random distribution sampling | Custom PRNG | `rand` crate already in dependency tree | Cryptographic quality not needed for test data |
| Full k-anonymity optimizer | Optimal generalization (NP-hard) | Greedy top-down generalization | Optimal k-anonymity is NP-hard; greedy is standard practice |

## Common Pitfalls

### Pitfall 1: Constant-Time Over-Reporting
**What goes wrong:** Every comparison involving a secret value gets flagged, including `password.verify(hash)` which is intentionally constant-time internally.
**Why it happens:** Naive taint tracking doesn't distinguish safe constant-time primitives from user code.
**How to avoid:** Maintain an allowlist of known-safe methods on secret types: `verify`, `hash`, `encrypt`, `decrypt`, `sign`. Only flag user-authored control flow.
**Warning signs:** Tests that use `password.verify()` trigger false positives.

### Pitfall 2: Contract Annotations on Non-Existent Parameters
**What goes wrong:** `@requires(x > 0)` references a parameter name that doesn't exist in the function signature.
**Why it happens:** Annotation expressions are parsed as general Expr nodes, parameter binding isn't validated.
**How to avoid:** In the contract pass, resolve all identifiers in `@requires`/`@ensures` expressions against the function's parameter list and return type.

### Pitfall 3: Property Test Infinite Loops
**What goes wrong:** Property test generates values that cause the tested function to hang (e.g., very large strings, deeply nested structures).
**Why it happens:** Unbounded generators.
**How to avoid:** Cap all generators: strings max 256 chars, arrays max 100 elements, integers within i32 range. Add per-test-case timeout (100ms).

### Pitfall 4: k-Anonymity on Non-Tabular Data
**What goes wrong:** User calls `.anonymize(k: 5)` on a single string or integer, which is meaningless.
**How to avoid:** Only support `.anonymize()` on array-of-struct values where quasi-identifiers can be identified. Error on scalar types.

### Pitfall 5: Annotation Parsing Conflicts
**What goes wrong:** New annotations `@requires`/`@ensures`/`@invariant`/`@property`/`@ai_risk_level` conflict with parser.
**Why it happens:** Parser already handles arbitrary `@name(args)` annotations -- but some new annotations take expression arguments (not just key:value pairs).
**How to avoid:** The parser already stores annotation args as `AnnotationArg { name, value: Expr }`. For `@requires(x > 0)`, use a single unnamed arg. Check how `@epsilon(0.1)` handles positional args -- it extracts the first arg's value directly.

## Code Examples

### Constant-Time Pass: Secret Taint Tracking

```rust
// Source: Tallow codebase pattern (dp_pass.rs, privacy_pass.rs)

/// Track whether an expression depends on a `secret` type variable.
fn expr_is_secret_tainted(
    &self,
    expr: &Expr,
    secret_vars: &HashSet<String>,
) -> bool {
    match &expr.kind {
        ExprKind::Ident(name) => secret_vars.contains(name),
        ExprKind::Binary { left, right, .. } => {
            self.expr_is_secret_tainted(left, secret_vars)
                || self.expr_is_secret_tainted(right, secret_vars)
        }
        ExprKind::FieldAccess { object, .. } => {
            self.expr_is_secret_tainted(object, secret_vars)
        }
        ExprKind::MethodCall { object, method, .. } => {
            // Safe methods on secret types don't propagate taint
            let safe_methods = ["verify", "hash", "encrypt", "decrypt", "sign", "redact"];
            if safe_methods.contains(&method.as_str()) {
                return false;
            }
            self.expr_is_secret_tainted(object, secret_vars)
        }
        ExprKind::Call { callee, args, .. } => {
            self.expr_is_secret_tainted(callee, secret_vars)
                || args.iter().any(|a| self.expr_is_secret_tainted(&a.value, secret_vars))
        }
        ExprKind::Index { object, index } => {
            // Secret-dependent indexing = variable-time memory access
            self.expr_is_secret_tainted(index, secret_vars)
        }
        _ => false,
    }
}

/// Check: if/match/while conditions must not depend on secret values
fn check_control_flow(&mut self, f: &FnDecl, secret_vars: &HashSet<String>) {
    // Walk all statements looking for branching on secrets
    for stmt in &f.body.stmts {
        self.check_stmt_for_secret_branches(stmt, secret_vars);
    }
}
```

### Constant-Time: What To Flag

```
// E1300: Secret-dependent branch
if password.len > threshold {    // ERROR: `password` is secret, branch depends on it
    ...
}

// E1301: Secret-dependent memory access
let byte = data[secret_index]   // ERROR: index depends on secret value

// E1302: Secret-dependent loop bound
for i in 0..secret_key.len {    // ERROR: loop iterations depend on secret
    ...
}

// OK: Known-safe operations on secrets
let valid = password.verify(hash)   // OK: verify is allowlisted
let h = password.hash()             // OK: hash is allowlisted
```

### Contract Annotation Validation

```rust
// contract_pass.rs
struct ContractInfo {
    requires: Vec<Expr>,    // precondition expressions
    ensures: Vec<Expr>,     // postcondition expressions (can reference `result`)
    invariants: Vec<Expr>,  // struct invariants
    span: Span,
}

// Validation checks:
// E1400: @requires references unknown identifier (not a parameter)
// E1401: @ensures references unknown identifier (not a param or `result`)
// E1402: @invariant on non-struct-method function
// E1403: duplicate @requires/@ensures on same function
// W1400: @ensures references parameter but not `result`
```

### Contract Runtime (Interpreter)

```rust
// In interp.rs, when calling a function with @requires:
// 1. Evaluate each @requires expression with params bound
// 2. If any returns false, RuntimeError with contract violation message
// 3. Execute function body
// 4. Evaluate each @ensures expression with params + `result` bound
// 5. If any returns false, RuntimeError with contract violation message

// For @invariant on impl methods:
// 1. Before method: evaluate invariants on `self`
// 2. Execute method
// 3. After method: evaluate invariants on `self`
```

### Property-Based Testing

```rust
// In main.rs run_tests(), after finding test_* functions:
// Also find @property annotated functions
let property_fns: Vec<&FnDecl> = program.items.iter().filter_map(|item| {
    if let Item::Fn(f) = item {
        if f.annotations.iter().any(|a| a.name == "property") {
            return Some(f);
        }
    }
    None
}).collect();

// For each property function:
// 1. Read parameter types from signature
// 2. Generate 100 random inputs per type (configurable via annotation)
// 3. Call function with each input set
// 4. If any call panics/fails assertion, shrink inputs and report minimal failing case
```

### Random Value Generators for Tallow Types

```rust
fn generate_random_value(ty: &Type, rng: &mut impl Rng) -> Value {
    match ty {
        Type::Bool => Value::Bool(rng.gen()),
        Type::Int(IntSize::I32) => Value::Int(rng.gen_range(-1000..=1000) as i128),
        Type::Int(IntSize::I64) => Value::Int(rng.gen_range(-100_000..=100_000) as i128),
        Type::Float(_) => Value::Float(rng.gen_range(-1000.0..1000.0)),
        Type::String => {
            let len = rng.gen_range(0..=64);
            let s: String = (0..len).map(|_| rng.gen_range(b'a'..=b'z') as char).collect();
            Value::String(s)
        }
        Type::Array(inner) => {
            let len = rng.gen_range(0..=20);
            let items = (0..len).map(|_| generate_random_value(inner, rng)).collect();
            Value::Array(items)
        }
        Type::Optional(inner) => {
            if rng.gen_bool(0.8) {
                generate_random_value(inner, rng)
            } else {
                Value::Nil
            }
        }
        _ => Value::Nil, // unsupported types get nil
    }
}
```

### k-Anonymity Implementation

```rust
// In interp.rs call_method, add:
"anonymize" => {
    // object must be Value::Array of Value::Struct
    // args[0] = k value (named arg k: N)
    // Algorithm:
    // 1. Extract quasi-identifier fields (all non-id, non-secret fields)
    // 2. Group records by quasi-identifier equivalence class
    // 3. For classes with < k members, generalize field values:
    //    - Numeric: round to nearest 10/100/1000 and re-check
    //    - String: truncate to prefix and re-check
    //    - If still < k after max generalization: suppress (remove) the record
    // 4. Return anonymized array
}
```

### Generalization Hierarchies

```
// Numeric generalization (age example):
// Level 0: 27 (exact)
// Level 1: 25-29 (5-year range) -> represented as midpoint 27
// Level 2: 20-29 (decade) -> represented as midpoint 25
// Level 3: * (suppressed)

// String generalization (zip code example):
// Level 0: "90210" (exact)
// Level 1: "9021*" (4 chars)
// Level 2: "902**" (3 chars)
// Level 3: "*****" (suppressed)
```

### Synthetic Data Generation

```rust
// Dataset.synthesize(schema, n: 1000) implementation:
// 1. Parse schema (struct type with field types)
// 2. For each field:
//    - Numeric: sample from uniform distribution in reasonable range
//    - String: generate random string of typical length
//    - Bool: 50/50
//    - Optional: 80% Some, 20% None
// 3. NO PII: never generate real names, emails, SSNs
// 4. Return Value::Array of Value::Struct

// In interpreter, handle as static method on "Dataset":
"Dataset" => match method {
    "synthesize" => {
        let schema = extract_type_from_args(&args)?;
        let n = extract_named_int(&args, "n")?.unwrap_or(100);
        let mut records = Vec::with_capacity(n);
        for _ in 0..n {
            records.push(generate_synthetic_record(&schema, &mut rng));
        }
        Ok(Value::Array(records))
    }
}
```

### EU AI Act Risk Level Annotation

```rust
// ai_risk_pass.rs
const VALID_RISK_LEVELS: &[&str] = &[
    "prohibited",     // Unacceptable risk - banned in EU
    "high",           // High risk - extensive compliance
    "limited",        // Limited risk - transparency obligations
    "minimal",        // Minimal risk - no obligations
];

// Validation:
// E1500: Unknown risk level (not in VALID_RISK_LEVELS)
// E1501: @ai_risk_level(.prohibited) - emit error: prohibited AI practices not allowed
// E1502: @ai_risk_level(.high) without required documentation fields:
//        - risk_assessment: true
//        - human_oversight: true
//        - data_governance: true
//        - transparency: true
// W1500: @ai_risk_level(.high) without logging_enabled: true

// Annotation syntax:
// @ai_risk_level(.high)                          -- minimal
// @ai_risk_level(
//     level: .high,
//     risk_assessment: true,
//     human_oversight: true,
//     data_governance: true,
//     transparency: true,
//     purpose: "credit scoring"
// )
```

### EU AI Act High-Risk Obligations

Per the EU AI Act, high-risk systems must satisfy:

| Obligation | Annotation Field | Compiler Check |
|------------|-----------------|----------------|
| Risk management system | `risk_assessment: true` | Warn if missing |
| Data governance | `data_governance: true` | Warn if missing |
| Technical documentation | `purpose: "..."` | Warn if missing |
| Record-keeping/logging | `logging_enabled: true` | Warn if missing |
| Transparency | `transparency: true` | Warn if missing |
| Human oversight | `human_oversight: true` | Error if missing for .high |
| Accuracy, robustness, cybersecurity | N/A | Informational only |

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Manual CT code review | LLVM builtin_ct_select (Trail of Bits) | 2025 | Compiler-level CT guarantees now possible |
| Runtime assertions only | C++26 Contracts (P2900) | 2024-2025 | Contracts becoming mainstream in systems languages |
| QuickCheck-style testing | Proptest with shrinking | 2018+ (Rust) | Shrinking minimal counterexamples is standard |
| Manual GDPR anonymization | Automated k-anonymity tools (ARX) | 2015+ | k-anonymity well-understood, l-diversity and t-closeness are extensions |
| No AI regulation | EU AI Act in force | Feb 2025 | First comprehensive AI regulation; prohibited practices enforceable |

## Open Questions

1. **Contract expression scope**
   - What we know: `@requires(x > 0)` needs to reference function parameters
   - What's unclear: Should `@ensures` support `old(x)` for comparing pre/post values?
   - Recommendation: Start without `old()` -- just support `result` and param names in `@ensures`. Add `old()` later if needed.

2. **Property test shrinking**
   - What we know: Shrinking finds minimal failing inputs by progressively simplifying
   - What's unclear: How deep should shrinking go for Tallow's type system?
   - Recommendation: Simple shrinking only -- halve integers, remove characters from strings, remove array elements. Max 100 shrink attempts.

3. **k-Anonymity quasi-identifier selection**
   - What we know: User calls `data.anonymize(k: 5)` but which fields are quasi-identifiers?
   - What's unclear: Should user specify QI fields or auto-detect?
   - Recommendation: Accept optional `qi_fields: ["age", "zip"]` named arg. If not provided, treat all non-`private`/`secret` typed fields as quasi-identifiers.

4. **Constant-time pass scope**
   - What we know: Should flag secret-dependent branches in user code
   - What's unclear: Should it run on ALL functions or only those marked `@constant_time`?
   - Recommendation: Run on ALL functions that have parameters of `secret` type. No opt-in annotation needed -- if you take a secret, your code must be constant-time. This matches Tallow's "illegal operations don't compile" philosophy.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust #[test] with inline module pattern |
| Config file | None -- standard `cargo test` |
| Quick run command | `cargo test ct_pass contract_pass ai_risk_pass -- --nocapture` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test` |

### Phase Requirements -> Test Map

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| SECPASS-01 | CT pass rejects secret-dependent if | unit | `cargo test ct_pass -- --nocapture` | No -- Wave 0 |
| SECPASS-01 | CT pass rejects secret-dependent index | unit | `cargo test ct_pass -- --nocapture` | No -- Wave 0 |
| SECPASS-01 | CT pass allows safe methods on secrets | unit | `cargo test ct_pass -- --nocapture` | No -- Wave 0 |
| SECPASS-02 | @requires catches precondition violation | unit | `cargo test contract_pass -- --nocapture` | No -- Wave 0 |
| SECPASS-02 | @ensures catches postcondition violation | unit | `cargo test contract_pass -- --nocapture` | No -- Wave 0 |
| SECPASS-02 | @invariant on struct methods | unit | `cargo test contract_pass -- --nocapture` | No -- Wave 0 |
| SECPASS-03 | @property runs property tests | integration | `cargo test property_test -- --nocapture` | No -- Wave 0 |
| PRIVX-03 | .anonymize(k: 5) generalizes data | unit | `cargo test anonymize -- --nocapture` | No -- Wave 0 |
| PRIVX-04 | Dataset.synthesize produces data | unit | `cargo test synthesize -- --nocapture` | No -- Wave 0 |
| PRIVX-06 | @ai_risk_level validation | unit | `cargo test ai_risk_pass -- --nocapture` | No -- Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test ct_pass contract_pass ai_risk_pass -- --nocapture`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] `src/ct_pass.rs` -- new file, covers SECPASS-01
- [ ] `src/contract_pass.rs` -- new file, covers SECPASS-02
- [ ] `src/ai_risk_pass.rs` -- new file, covers PRIVX-06
- [ ] Interpreter extensions for anonymize/synthesize/contracts -- covers PRIVX-03, PRIVX-04, SECPASS-02 runtime
- [ ] Test runner extension for @property -- covers SECPASS-03

## Sources

### Primary (HIGH confidence)
- Tallow codebase: `src/dp_pass.rs`, `src/privacy_pass.rs`, `src/sandbox_pass.rs`, `src/lineage_pass.rs` -- proven pass patterns
- Tallow codebase: `src/ast.rs` -- Annotation, ExprKind, TypeQualifier::Secret definitions
- Tallow codebase: `src/main.rs` lines 369-429 -- pass registration pattern
- Tallow codebase: `src/interp.rs` lines 4043+ -- call_method dispatch pattern
- [Trail of Bits: Constant-time support in LLVM](https://blog.trailofbits.com/2025/12/02/introducing-constant-time-support-for-llvm-to-protect-cryptographic-code/) -- CT verification approaches
- [FaCT DSL paper (PLDI 2019)](https://ranjitjhala.github.io/static/fact_dsl.pdf) -- secret type system for CT
- [EU AI Act official summary](https://artificialintelligenceact.eu/high-level-summary/) -- risk levels and obligations
- [k-anonymity (Sweeney 2002)](https://dataprivacylab.org/dataprivacy/projects/kanonymity/kanonymity2.pdf) -- generalization/suppression algorithms

### Secondary (MEDIUM confidence)
- [Rust contracts crate](https://docs.rs/contracts) -- @requires/@ensures/@invariant pattern reference
- [proptest crate](https://docs.rs/proptest) -- Arbitrary trait and shrinking strategy reference
- [CT-LLVM (2025)](https://eprint.iacr.org/2025/338.pdf) -- large-scale constant-time analysis

### Tertiary (LOW confidence)
- Synthetic data generation approach -- based on general knowledge of statistical sampling; no specific Tallow-applicable tool verified

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- all features implementable with existing codebase patterns and zero new dependencies
- Architecture: HIGH -- six existing compiler passes provide exact template
- Constant-time analysis: HIGH -- FaCT and Trail of Bits provide well-documented approaches; AST-level taint tracking is straightforward
- Contracts: HIGH -- Eiffel/Rust contracts crate provide clear model; runtime assertions avoid SMT complexity
- Property testing: MEDIUM -- generator and shrinking implementation is well-understood but integration with Tallow's test runner needs design work
- k-Anonymity: MEDIUM -- algorithm is well-documented but mapping to Tallow's Value type system needs careful implementation
- Synthetic data: MEDIUM -- simple distribution sampling is straightforward but schema parsing from type info needs design
- EU AI Act: HIGH -- risk levels and obligations are clearly defined in regulation

**Research date:** 2026-03-06
**Valid until:** 2026-04-06 (stable domain, EU AI Act obligations fixed)
