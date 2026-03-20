# Phase 21: Privacy & Consent - Research

**Researched:** 2026-03-06
**Domain:** Differential privacy, consent management, jurisdiction enforcement, erasable data tracking
**Confidence:** HIGH

## Summary

Phase 21 adds five major privacy/consent features to the Tallow compiler and interpreter: (1) differential privacy epsilon budget tracking via `@epsilon` annotations with Laplace/Gaussian noise primitives, (2) `Consent<T>` wrapper types that gate data access on valid consent chains, (3) `@jurisdiction` enforcement preventing cross-border data transfers without adequacy decisions, (4) `@erasable` type qualifier tracking all copies for guaranteed deletion, and (5) automated Privacy Impact Assessment generation via `tallow pia`.

All five features build directly on existing infrastructure: the annotation parser already handles key-value annotation args (proven by `@legal`, `@agent_task`, `@dns_policy`), the type system already has `Type::Private`/`Type::Secret` wrappers as precedent, and the privacy pass already walks the AST checking type flow. The new features follow the same patterns -- new annotation types, new `Type` enum variants, new compiler passes, and new interpreter `Value` variants.

**Primary recommendation:** Implement as three plans: (1) differential privacy (`@epsilon` + noise primitives + budget tracking pass), (2) consent and jurisdiction (`Consent<T>` wrapper + `@jurisdiction` + cross-border checks), (3) erasability and PIA (`@erasable` copy tracking + `purge()` + `tallow pia` CLI command).

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| PRIV-01 | `@epsilon(value)` annotation tracks DP budget per function | New annotation parsed like `@legal`; new compiler pass accumulates epsilon across call graph |
| PRIV-02 | Laplace and Gaussian noise as built-in primitives | `data.add_noise(epsilon: 0.1)` method on numeric values; sensitivity parameter; implemented in interpreter + stdlib |
| PRIV-03 | Privacy budget accounting across composition at compile time | DPBudgetPass walks call graph summing epsilon; warns when cumulative > configurable threshold |
| PRIV-04 | Data minimization via `@purpose("analytics")` annotation | Purpose annotations on functions; cross-reference at call sites to prevent purpose drift |
| PRIV-05 | `Consent<T>` wrapper type with consent withdrawal propagation | New `Type::Consent(Box<Type>)` + `Value::Consent` with consent ID tracking |
| PRIVX-01 | `@jurisdiction(.eu)` on types causes cross-border transfer compile errors | New annotation on type aliases/structs; jurisdiction pass checks data flow across jurisdiction boundaries |
| PRIVX-02 | `@erasable` type qualifier tracks all copies; `purge(user_id)` guarantees deletion | New `Type::Erasable(Box<Type>)` + runtime copy registry + `purge()` built-in |
| PRIVX-05 | `tallow pia` auto-generates Privacy Impact Assessment from code analysis | CLI command that analyzes AST annotations to generate DPIA document |
</phase_requirements>

## Standard Stack

### Core (No New Dependencies Required)

All features are compiler/interpreter passes and built-in types -- no external crates needed.

| Component | Implementation | Purpose |
|-----------|---------------|---------|
| `src/dp_pass.rs` | New compiler pass | Differential privacy budget tracking across function composition |
| `src/consent_pass.rs` | New compiler pass | Consent chain validation and jurisdiction enforcement |
| `src/erasure_pass.rs` | New compiler pass | Erasable copy tracking and purge completeness verification |
| `src/typeck.rs` | Extended | New Type variants: Consent, Erasable, Jurisdiction |
| `src/interp.rs` | Extended | New Value variants + noise primitives + consent/erasure runtime |
| `src/main.rs` | Extended | `tallow pia` CLI command |

### Supporting (Already in Cargo.toml)

| Library | Purpose | Already Available |
|---------|---------|-------------------|
| `rand` | Laplace/Gaussian noise sampling | Yes (via rand crate, already used) |
| `serde_json` | PIA report output (JSON format) | Yes (already in deps) |
| `chrono` | Timestamps for PIA reports | Yes (already in deps) |

### No New Dependencies

Laplace distribution sampling: `Laplace(0, b)` can be generated from two uniform random samples: `X = -b * sign(U) * ln(1 - 2|U|)` where U ~ Uniform(-0.5, 0.5). No need for a statistics crate.

Gaussian noise: Use Box-Muller transform from two uniform samples. Already standard technique, no crate needed.

## Architecture Patterns

### Recommended Project Structure

```
src/
  dp_pass.rs           # @epsilon budget tracking + @purpose enforcement
  consent_pass.rs      # Consent<T> validation + @jurisdiction cross-border checks
  erasure_pass.rs      # @erasable copy tracking + purge completeness
  typeck.rs            # Extended: Consent<T>, Erasable<T>, Jurisdiction types
  privacy_pass.rs      # Existing: unchanged (private/secret flow)
  legal_pass.rs        # Existing: unchanged (@legal validation)
  interp.rs            # Extended: noise primitives, consent runtime, erasure registry
  main.rs              # Extended: `tallow pia` command
```

### Pattern 1: Annotation-Driven Compiler Pass (Proven Pattern)

**What:** Parse annotation args from AST, validate constraints, emit diagnostics.
**When to use:** Every new annotation (`@epsilon`, `@jurisdiction`, `@purpose`, `@erasable`).
**Example (from existing `legal_pass.rs`):**

```rust
// Each new pass follows this exact pattern:
pub struct DPBudgetPass<'a> {
    program: &'a Program,
    env: &'a TypeEnv,
    pub diags: Diagnostics,
}

impl<'a> DPBudgetPass<'a> {
    pub fn new(program: &'a Program, env: &'a TypeEnv) -> Self { ... }
    pub fn check(mut self) -> Diagnostics {
        for item in &self.program.items {
            if let Item::Fn(f) = item {
                self.check_function(f);
            }
        }
        self.diags
    }
}
```

### Pattern 2: Type Wrapper (Proven Pattern)

**What:** New `Type` enum variant wrapping an inner type, with flow tracking through the type system.
**When to use:** `Consent<T>`, `@erasable` types.
**Example (from existing `Type::Private`):**

```rust
// In typeck.rs Type enum:
Consent(Box<Type>),           // Consent-gated data
Erasable(Box<Type>),          // Erasure-tracked data

// Helper methods:
pub fn is_consent(&self) -> bool { matches!(self, Type::Consent(_)) }
pub fn is_erasable(&self) -> bool { matches!(self, Type::Erasable(_)) }
```

### Pattern 3: Value Wrapper (Proven Pattern)

**What:** New `Value` enum variant in the interpreter that wraps inner values with metadata.
**When to use:** `Consent<T>` at runtime (carries consent ID), `@erasable` at runtime (carries copy registry).
**Example (from existing `Value::Private`):**

```rust
// In interp.rs Value enum:
Consent {
    inner: Box<Value>,
    consent_id: String,
    purposes: Vec<String>,
    withdrawn: bool,
},
Erasable {
    inner: Box<Value>,
    erasure_id: String,    // links to global copy registry
},
```

### Pattern 4: Annotation on Type Aliases (New Pattern)

**What:** Annotations on `type` declarations, not just functions. Currently TypeAlias has `qualifier` (Private/Secret) but no annotations.
**When to use:** `@jurisdiction(.eu)` and `@erasable` on type declarations.
**Design:** Extend `TypeAlias` struct with `annotations: Vec<Annotation>` field, same as `FnDecl`.

```rust
// In ast.rs:
pub struct TypeAlias {
    pub annotations: Vec<Annotation>,  // NEW
    pub name: String,
    pub qualifier: Option<TypeQualifier>,
    pub ty: TypeExpr,
    pub span: Span,
}
```

### Anti-Patterns to Avoid

- **Global mutable epsilon budget:** Do NOT use a global mutable counter for epsilon tracking. Instead, compute budget statically by walking the call graph and summing annotations. The budget is a compile-time concept, not runtime.
- **Consent as a boolean:** Do NOT implement consent as a simple true/false. Consent requires an ID (for traceability), purposes (for purpose limitation), and withdrawal propagation. Use a struct, not a flag.
- **Copy tracking via reference counting:** Do NOT try to track erasable copies via Rust's reference counting. Use an explicit registry (HashMap) that maps erasure IDs to copy locations. This is a logical concept, not a memory management concept.
- **Hardcoding jurisdiction lists:** Do NOT hardcode adequacy decision countries in the pass. Use a data-driven lookup table that can be updated independently. Adequacy decisions change (Brazil added Jan 2026, UK renewed Dec 2025).

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Laplace noise | Custom distribution library | Direct formula: `-b * sign(U) * ln(1 - 2|U|)` | Only 3 lines of code, well-known formula |
| Gaussian noise | Full stats crate | Box-Muller transform | 5 lines of code, no dependencies |
| EU adequacy list | Compile-time constant | Data table in `consent_pass.rs` | Must be updatable; ~16 countries |
| DPIA template | Complex report engine | String template with AST data injection | Output is a structured JSON/text report |

## Common Pitfalls

### Pitfall 1: Epsilon Composition is Not Additive for All Mechanisms
**What goes wrong:** Naively summing epsilon values across sequential queries. This is correct for basic composition but not for advanced composition.
**Why it happens:** Basic sequential composition theorem says total epsilon = sum of individual epsilons. But advanced composition and Renyi DP give tighter bounds.
**How to avoid:** For Phase 21 (v0.4), use basic sequential composition (simple sum). This is the conservative choice. Flag advanced composition as a future enhancement. The compiler should warn when cumulative epsilon exceeds a threshold, not hard-error, because the "right" threshold is application-dependent.
**Warning signs:** If tests show epsilon budgets that seem unreasonably large for simple programs.

### Pitfall 2: Consent Withdrawal Must Be Synchronous
**What goes wrong:** Consent withdrawal doesn't propagate to derived values.
**Why it happens:** Data derived from consented data (e.g., `let name_upper = user.name.to_upper()`) may not carry the consent wrapper if the type system doesn't propagate it.
**How to avoid:** `Consent<T>` must propagate through all transformations. Any operation on `Consent<T>` returns `Consent<U>`. The consent ID is inherited. Withdrawal marks all values with that consent ID as invalid.
**Warning signs:** Being able to access inner data of a derived value after consent withdrawal.

### Pitfall 3: Jurisdiction Depends on Data Type, Not Function Location
**What goes wrong:** Checking jurisdiction of the function rather than the data being transferred.
**Why it happens:** Easy to conflate "this function runs in EU" with "this data is EU data."
**How to avoid:** `@jurisdiction` is a type qualifier. The check happens at data flow boundaries: when a `@jurisdiction(.eu)` value is passed to a function that writes to a non-adequate jurisdiction. The function's own jurisdiction is irrelevant -- it's about where the data goes.
**Warning signs:** Tests passing when data crosses borders because the function has the right annotation.

### Pitfall 4: Erasable Copy Tracking Cannot Be Perfect at Compile Time
**What goes wrong:** Trying to statically guarantee ALL copies are tracked, including those in arrays, maps, or serialized forms.
**Why it happens:** Aliasing and serialization make perfect tracking impossible in a general-purpose language.
**How to avoid:** Track at the type level (all assignments, function passes, struct fields are tracked). Acknowledge that serialization to disk/network is a boundary where the compiler emits a warning. The `purge()` built-in guarantees deletion of all tracked copies but cannot guarantee deletion of serialized external copies.
**Warning signs:** Tests that serialize erasable data and expect purge to find the serialized copy.

### Pitfall 5: PIA Generation Scope Creep
**What goes wrong:** Trying to generate a complete, legally-binding DPIA document from code analysis alone.
**Why it happens:** DPIAs require organizational context (DPO info, processing purposes, impact assessment) that doesn't exist in code.
**How to avoid:** `tallow pia` generates a technical DPIA section from code analysis: data types processed, legal bases declared, retention periods, cross-border transfers, epsilon budgets. It does NOT generate the full organizational DPIA -- that requires human input.
**Warning signs:** Adding interactive questionnaires to the CLI tool.

## Code Examples

### Differential Privacy Budget Annotation

```tallow
// @epsilon annotation on a function
@epsilon(0.1)
@legal(basis: .research, purpose: "aggregate statistics")
fn average_salary(employees: []Employee) -> f64 {
    let raw_avg = employees.map { e -> e.salary }.sum() / employees.len as f64
    raw_avg.add_noise(epsilon: 0.1, sensitivity: 200000.0)
}

// Compiler tracks: this function consumes 0.1 epsilon
// If called 100 times, total = 10.0 epsilon -> warning if threshold < 10.0
```

### Noise Primitive Implementation (Interpreter)

```rust
// In interp.rs method dispatch for add_noise:
"add_noise" => {
    let epsilon = get_named_arg_f64(args, "epsilon")?;
    let sensitivity = get_named_arg_f64(args, "sensitivity").unwrap_or(1.0);
    let mechanism = get_named_arg_str(args, "mechanism").unwrap_or("laplace".to_string());

    let val = match &*obj {
        Value::Float(f) => *f,
        Value::Int(i) => *i as f64,
        _ => return Err("add_noise requires numeric value".into()),
    };

    let noise = match mechanism.as_str() {
        "laplace" => laplace_noise(sensitivity / epsilon),
        "gaussian" => gaussian_noise(sensitivity, epsilon, 1e-6),
        _ => return Err("unknown mechanism".into()),
    };

    Ok(Value::Float(val + noise))
}

fn laplace_noise(scale: f64) -> f64 {
    let u: f64 = rand::random::<f64>() - 0.5;
    -scale * u.signum() * (1.0 - 2.0 * u.abs()).ln()
}

fn gaussian_noise(sensitivity: f64, epsilon: f64, delta: f64) -> f64 {
    let sigma = sensitivity * (2.0 * (1.25 / delta).ln()).sqrt() / epsilon;
    // Box-Muller transform
    let u1: f64 = rand::random();
    let u2: f64 = rand::random();
    sigma * (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
}
```

### Consent<T> Wrapper Type

```tallow
// Consent-gated data access
let user_data: Consent<UserProfile> = get_user_profile(user_id, consent: "consent-2024-v3")

// Must unwrap with consent check
let profile = user_data.with_consent { data ->
    // data is the raw UserProfile, accessible only inside this block
    process(data)
}

// Direct access is a compile error:
let profile = user_data.inner  // COMPILE ERROR: Consent<T> requires .with_consent {}

// Consent withdrawal
consent_manager.withdraw("consent-2024-v3")
// All Consent values with this ID are now invalid
let profile = user_data.with_consent { data -> data }  // RUNTIME ERROR: consent withdrawn
```

### Jurisdiction Enforcement

```tallow
@jurisdiction(.eu)
type EUUserData = private String

@legal(basis: .contract, personal_data: true, jurisdiction: [.eu], retain_for: 365.days)
fn process_eu_user(data: EUUserData) -> Result<()> {
    // OK: processing within EU jurisdiction
    db.store(data)?
    Ok(())
}

fn send_to_us(data: EUUserData) {
    us_server.send(data)
    // COMPILE ERROR: EUUserData has @jurisdiction(.eu)
    // Cross-border transfer to .us requires adequacy decision
    // US is only adequate via Data Privacy Framework certification
}
```

### Erasable Type and Purge

```tallow
@erasable
type UserRecord = struct {
    id: u64,
    email: Email,
    name: Name,
}

fn store_user(user: UserRecord) {
    db.insert("users", user)       // Compiler tracks: copy #1 in db
    cache.set(user.id, user)       // Compiler tracks: copy #2 in cache
    log.info("stored user {user.id}")  // OK: id is not private
}

fn handle_erasure_request(user_id: u64) {
    purge(user_id)  // Deletes from ALL tracked locations: db + cache
    // Compiler verifies: all known copy locations are purged
}
```

### EU Adequacy Decision Lookup Table

```rust
// In consent_pass.rs:
fn is_adequate_jurisdiction(source: &str, dest: &str) -> bool {
    if source == dest { return true; }

    // EU adequate countries (as of Jan 2026)
    const EU_ADEQUATE: &[&str] = &[
        "eu", "eea",  // EU/EEA itself
        "ad",  // Andorra
        "ar",  // Argentina
        "ca",  // Canada (PIPEDA commercial only)
        "fo",  // Faroe Islands
        "gg",  // Guernsey
        "im",  // Isle of Man
        "il",  // Israel
        "je",  // Jersey
        "nz",  // New Zealand
        "ch",  // Switzerland
        "uy",  // Uruguay
        "jp",  // Japan (private sector)
        "uk",  // UK (renewed Dec 2025)
        "kr",  // South Korea
        "br",  // Brazil (adopted Jan 2026)
        "us",  // US (via DPF certification only -- flag as conditional)
    ];

    if source == "eu" {
        return EU_ADEQUATE.contains(&dest);
    }
    // Other jurisdictions have their own adequacy rules
    // For now, non-EU jurisdictions default to permissive (warn, don't error)
    true
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Manual epsilon tracking | Automated DP budget accountants (Google DP library, OpenDP) | 2019-2023 | Compiler-level tracking is novel, no precedent in production languages |
| Consent as checkbox | Consent as typed data wrapper with propagation | GDPR Art. 7 (2018) | No language has compile-time consent enforcement; Tallow would be first |
| Manual cross-border assessment | Automated adequacy checking tools | 2020-2024 | Type-level jurisdiction enforcement is novel |
| Manual data mapping for erasure | Data lineage tools (external to code) | 2020-present | Compile-time copy tracking is novel, best-effort by nature |
| Manual DPIA documents | Semi-automated DPIA tools | 2023-2025 | Code-derived DPIA sections reduce effort 60-80% per industry reports |

## Open Questions

1. **Epsilon threshold configurability**
   - What we know: The "right" epsilon threshold is application-dependent. Apple uses epsilon ~4-8 for local DP, Google uses ~1-2 for central DP.
   - What's unclear: Should the default threshold be in `tallow.toml` or per-annotation?
   - Recommendation: Default to `tallow.toml` config (`[privacy] epsilon_budget = 1.0`), overridable per-function with `@epsilon(0.1, budget: 5.0)`.

2. **Consent<T> method surface area**
   - What we know: Need `.with_consent {}` accessor, consent ID tracking, withdrawal.
   - What's unclear: Should Consent support chaining (consent derived from another consent)?
   - Recommendation: For v0.4, keep it simple: single consent ID per wrapper. Consent chains (derived consent) are a v0.5 feature.

3. **US adequacy status complexity**
   - What we know: US is only adequate via Data Privacy Framework self-certification, not blanket adequacy.
   - What's unclear: Should the compiler distinguish DPF-certified US entities from non-certified?
   - Recommendation: Treat US as conditional. Emit a warning (not error): "US transfer requires DPF certification verification." The compiler can't verify DPF membership at compile time.

4. **@erasable serialization boundary**
   - What we know: Compile-time tracking works for in-memory copies. Serialization (to disk, network) creates copies outside the type system's reach.
   - What's unclear: How to handle `db.insert(erasable_value)` -- the DB is an external system.
   - Recommendation: The compiler tracks all in-code copies. `purge()` emits deletion calls for tracked storage locations. For external systems (DBs), the compiler verifies that a corresponding `db.delete()` exists in the purge path. This is best-effort, not a formal guarantee.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust built-in `#[test]` + `cargo test` |
| Config file | `Cargo.toml` (existing) |
| Quick run command | `cargo test --lib dp_pass consent_pass erasure_pass -- --test-threads=1` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test` |

### Phase Requirements to Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| PRIV-01 | `@epsilon(0.1)` parsed and tracked | unit | `cargo test --lib dp_pass::tests -x` | Wave 0 |
| PRIV-02 | `add_noise` applies Laplace/Gaussian | unit | `cargo test --lib interp::tests::test_add_noise -x` | Wave 0 |
| PRIV-03 | Budget accounting warns on threshold | unit | `cargo test --lib dp_pass::tests::budget -x` | Wave 0 |
| PRIV-04 | `@purpose` blocks cross-purpose use | unit | `cargo test --lib dp_pass::tests::purpose -x` | Wave 0 |
| PRIV-05 | `Consent<T>` prevents raw access | unit | `cargo test --lib consent_pass::tests -x` | Wave 0 |
| PRIVX-01 | `@jurisdiction` blocks cross-border | unit | `cargo test --lib consent_pass::tests::jurisdiction -x` | Wave 0 |
| PRIVX-02 | `@erasable` tracks copies, purge works | unit | `cargo test --lib erasure_pass::tests -x` | Wave 0 |
| PRIVX-05 | `tallow pia` generates report | integration | `cargo test --lib main::tests::pia -x` | Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test --lib dp_pass consent_pass erasure_pass`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] `src/dp_pass.rs` -- new file, covers PRIV-01, PRIV-03, PRIV-04
- [ ] `src/consent_pass.rs` -- new file, covers PRIV-05, PRIVX-01
- [ ] `src/erasure_pass.rs` -- new file, covers PRIVX-02
- [ ] `tests/fixtures/dp_valid.tl` -- DP annotation test fixture
- [ ] `tests/fixtures/consent_valid.tl` -- Consent type test fixture
- [ ] `tests/fixtures/erasure_valid.tl` -- Erasable type test fixture
- [ ] `tests/fixtures/jurisdiction_valid.tl` -- Jurisdiction test fixture

## Error Code Allocation

Following the project convention (E0xxx for errors, W0xxx for warnings):

| Code | Type | Description |
|------|------|-------------|
| E0500 | Error | Function using noise primitive missing `@epsilon` annotation |
| E0501 | Error | `@epsilon` value must be positive float |
| E0502 | Error | `Consent<T>` inner value accessed without `.with_consent {}` |
| E0503 | Error | Consent ID not found or withdrawn |
| E0504 | Error | Cross-border transfer of `@jurisdiction` data to non-adequate country |
| E0505 | Error | `@erasable` data stored without tracked purge path |
| E0506 | Error | `@purpose` violation: data used beyond declared purpose |
| W0500 | Warning | Cumulative epsilon budget exceeds configured threshold |
| W0501 | Warning | US transfer requires DPF certification verification |
| W0502 | Warning | `@erasable` data serialized to external system -- purge may be incomplete |
| W0503 | Warning | No `purge()` handler found for `@erasable` type |

## Sources

### Primary (HIGH confidence)
- Project source: `src/privacy_pass.rs` -- existing privacy flow analysis pattern (proven architecture)
- Project source: `src/legal_pass.rs` -- existing annotation parsing and validation pattern
- Project source: `src/typeck.rs` -- Type enum with Private/Secret/Trusted wrappers
- Project source: `src/ast.rs` -- Annotation, TypeAlias, FnDecl structures
- Project source: `src/interp.rs` -- Value enum with Private/Secret wrappers

### Secondary (MEDIUM confidence)
- [EU adequacy decisions](https://commission.europa.eu/law/law-topic/data-protection/international-dimension-data-protection/adequacy-decisions_en) -- Official EU Commission list of adequate countries
- [Differential Privacy Wikipedia](https://en.wikipedia.org/wiki/Additive_noise_differential_privacy_mechanisms) -- Laplace and Gaussian mechanism formulas
- [GDPR Article 17](https://gdpr-info.eu/art-17-gdpr/) -- Right to erasure requirements
- [OpenMined - Choosing Epsilon](https://openmined.org/blog/choosing-epsilon/) -- Practical epsilon selection guidance

### Tertiary (LOW confidence)
- [Springer - Automating privacy assessments](https://link.springer.com/article/10.1007/s10515-026-00601-4) -- Academic research on automated DPIA generation
- [Medium - Privacy budget technical perspective](https://medium.com/@entiovi.research/understanding-the-privacy-budget-in-differential-privacy-a-technical-perspective-3664185042e6) -- Budget allocation strategies

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- all features are extensions of proven patterns already in the codebase
- Architecture: HIGH -- follows established annotation + pass + type wrapper patterns exactly
- Differential privacy math: HIGH -- Laplace/Gaussian mechanisms are well-understood, formulas verified
- Jurisdiction adequacy list: MEDIUM -- list is current as of Jan 2026 but changes periodically
- Erasable copy tracking completeness: MEDIUM -- compile-time tracking is best-effort by design
- PIA generation scope: MEDIUM -- what to include vs. exclude requires iteration

**Research date:** 2026-03-06
**Valid until:** 2026-04-06 (30 days -- stable domain, adequacy list may update)
