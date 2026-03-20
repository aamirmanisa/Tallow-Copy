# Phase 32: Formal Contracts & Safety Levels - Research

**Researched:** 2026-03-17
**Domain:** Formal verification (contract programming, SMT-LIB2 export), functional safety (DO-178C, ISO 26262, IEC 61508)
**Confidence:** HIGH

## Summary

Phase 32 extends Tallow's existing contract programming system (Phase 25) with three capabilities: (1) enhanced requires/ensures/invariant syntax that already parses and validates in `contract_pass.rs` with runtime enforcement in `interp.rs`, (2) a new `@safety_critical` annotation with a compile-time safety level lattice preventing unsafe cross-level calls, and (3) SMT-LIB2 verification condition export enabling external Z3 verification of contracts, plus build-profile-controlled runtime assertion injection.

The existing contract infrastructure is substantial. Phase 25 delivered `contract_pass.rs` (E1300-E1306, W1300) validating `@requires`/`@ensures`/`@invariant` annotations, and `interp.rs` already evaluates these contracts at runtime (preconditions before function body, postconditions after, invariants on impl methods). What Phase 32 adds is: (a) the `@safety_critical` annotation with a new `safety_pass.rs` compiler pass, (b) SMT-LIB2 text generation from contract expressions in a new `smt_export.rs` module, and (c) build-profile awareness for enabling/disabling runtime assertions.

The safety level lattice spans three standards: DO-178C (DAL-A through DAL-E), ISO 26262 (ASIL-A through ASIL-D plus QM), and IEC 61508 (SIL-1 through SIL-4). The compiler enforces a strict partial order: a higher-safety function cannot call a lower-safety function without explicit `@downgrade` annotation. This is analogous to how the privacy pass prevents private data from flowing into public contexts.

**Primary recommendation:** Implement as two new files (`src/safety_pass.rs` for safety level validation, `src/smt_export.rs` for SMT-LIB2 generation), extend `contract_pass.rs` for SMT awareness, and add build-profile toggle logic in `interp.rs`.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| FCON-01 | `requires(x > 0)` / `ensures(result >= 0)` / `invariant(self.count <= self.max)` syntax parses and validates | Already implemented in contract_pass.rs (Phase 25). Verify and extend as needed. |
| FCON-02 | Contract expressions support arithmetic, comparison, logical operators on params/result/self.fields | Existing collect_idents_from_expr covers this. May need minor extension for nested expressions. |
| FCON-03 | Contract violations at runtime produce clear error messages with function name and condition | Already implemented in interp.rs lines 4426-4502. |
| FCON-04 | Contracts compose across function calls (callee contracts checked at call site) | Already works via runtime evaluation. No compile-time composition needed in this phase. |
| FCON-05 | SMT-LIB2 export generates Z3-compatible verification conditions from contracts | New smt_export.rs module translating contract AST expressions to SMT-LIB2 text. |
| FCON-06 | `tallow verify` CLI command exports SMT-LIB2 and optionally invokes Z3 | New CLI subcommand in main.rs. |
| SAFE-01 | `@safety_critical(level: .asil_d)` annotation parses and validates | New safety_pass.rs with annotation parsing. |
| SAFE-02 | Safety level lattice prevents calling lower-safety functions without explicit downgrade | Call-graph validation in safety_pass.rs. |
| SAFE-03 | DO-178C DAL-A through DAL-E ordering enforced at compile time | Safety level enum with numeric ordering. |
| SAFE-04 | Runtime assertion injection toggled by build profile (debug=on, release=configurable) | Build profile flag in interpreter and CLI. |
</phase_requirements>

## Standard Stack

### Core (All Rust, no new dependencies)

| Component | File | Purpose | Why |
|-----------|------|---------|-----|
| safety_pass.rs | `src/safety_pass.rs` | @safety_critical annotation validation + call-graph safety level enforcement | New compiler pass following proven two-phase pattern |
| smt_export.rs | `src/smt_export.rs` | SMT-LIB2 text generation from contract expressions | New module for Z3-compatible output |
| contract_pass.rs | `src/contract_pass.rs` | Existing contract pass (Phase 25) -- minor extensions | Already implemented, may need enum variants for SMT support |
| interp.rs | `src/interp.rs` | Build-profile-aware contract assertion injection | Already has runtime contract checks, add profile toggle |
| main.rs | `src/main.rs` | `tallow verify` CLI command, pass registration, build profile flags | Existing CLI entry point |

### Supporting

| Library | Already Present | Purpose | When to Use |
|---------|----------------|---------|-------------|
| No new crates needed | - | All features implementable with existing codebase | - |

SMT-LIB2 is a plain text format. No Z3 library binding needed -- Tallow generates `.smt2` files that users feed to an external Z3 installation. This is the standard approach (Dafny, SPARK Ada, Frama-C all generate VCs as text files).

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Text-based SMT-LIB2 export | z3-sys Rust bindings | z3-sys adds 50MB+ build dep and requires Z3 installed; text export is portable and can be used with any SMT solver (Z3, CVC5, MathSAT) |
| Compile-time safety lattice | Runtime safety checks only | Runtime defeats the purpose -- safety-critical code needs compile-time guarantees. Lattice check is cheap (call-graph walk). |
| Single unified safety level | Separate DO-178C/ISO 26262/IEC 61508 enums | A unified numeric level with standard-specific aliases is cleaner and enables cross-standard comparison |

## Architecture Patterns

### Safety Level Unified Lattice

All three standards map to a single numeric ordering (0 = highest safety, higher = lower safety):

```
Level 0: DO-178C DAL-A  / ISO 26262 ASIL-D / IEC 61508 SIL-4  (catastrophic)
Level 1: DO-178C DAL-B  / ISO 26262 ASIL-C / IEC 61508 SIL-3  (hazardous/severe)
Level 2: DO-178C DAL-C  / ISO 26262 ASIL-B / IEC 61508 SIL-2  (major)
Level 3: DO-178C DAL-D  / ISO 26262 ASIL-A / IEC 61508 SIL-1  (minor)
Level 4: DO-178C DAL-E  / ISO 26262 QM     / (none)            (no safety effect)
Level 5: (no annotation) — unrestricted code
```

The rule: **a function at level N cannot call a function at level M where M > N** (lower safety cannot be called from higher safety context) without explicit `@downgrade(reason: "...")`.

### Proven Pass Structure (from existing codebase)

```rust
pub struct SafetyPass<'a> {
    program: &'a Program,
    pub diags: Diagnostics,
    /// Map function name -> safety level (0-5)
    fn_safety_levels: HashMap<String, u8>,
}

impl<'a> SafetyPass<'a> {
    pub fn new(program: &'a Program) -> Self { ... }

    pub fn check(mut self) -> Diagnostics {
        // Phase 1: Collect @safety_critical annotations
        for item in &self.program.items { ... }
        // Phase 2: Validate call graph (no upward safety violations)
        for item in &self.program.items { ... }
        self.diags
    }
}
```

### SMT-LIB2 Verification Condition Generation

For a function with contracts:
```tallow
@requires(x > 0)
@ensures(result >= 0)
fn sqrt(x: f64) -> f64 { ... }
```

The generated SMT-LIB2 file:
```smt2
; Verification conditions for function: sqrt
; Generated by Tallow compiler

(set-logic QF_LRA)  ; Quantifier-Free Linear Real Arithmetic

; Parameters
(declare-const x Real)

; Return value
(declare-const result Real)

; Precondition: x > 0
(assert (> x 0.0))

; Postcondition negated (check if violation is possible)
; If UNSAT -> postcondition always holds given precondition
(assert (not (>= result 0.0)))

(check-sat)
; Expected: unsat (postcondition always holds)
; If sat: get-model shows counterexample
(get-model)
```

### Error Code Ranges

| Pass | Error Codes | Warning Codes |
|------|-------------|---------------|
| Contract (existing) | E1300-E1306 | W1300 |
| Safety levels (new) | E2100-E2109 | W2100-W2109 |

E21xx is confirmed free. Error codes:
- E2100: Unknown safety level in @safety_critical
- E2101: @safety_critical function calls lower-safety function without @downgrade
- E2102: @downgrade without reason string
- E2103: @safety_critical on non-function item
- E2104: Conflicting safety levels (e.g., both .asil_d and .dal_a on same function)
- W2100: @safety_critical function calls function without safety annotation (implicitly level 5)

### Recommended File Structure

```
src/
  safety_pass.rs       # SAFE-01..04: @safety_critical annotation + call-graph validation
  smt_export.rs        # FCON-05..06: SMT-LIB2 generation from contract expressions
  contract_pass.rs     # Existing (Phase 25) -- minor extensions if needed
  interp.rs            # Extended: build-profile contract toggle
  main.rs              # Extended: tallow verify command, safety pass registration
  lib.rs               # Extended: pub mod safety_pass, smt_export
```

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| SMT solver | Custom theorem prover in Rust | Text export to Z3/CVC5 | Full solver is millions of LOC; text export lets users use any solver |
| Safety standard database | Full DO-178C/ISO 26262/IEC 61508 requirements engine | Static lookup table mapping level names to numeric order | Standards are well-defined enums; full compliance engines are separate tools |
| Call-graph construction | Custom interprocedural analysis | AST-level function call extraction (same as opsec_pass, agent_safety_pass) | Tallow already has this pattern proven in 5+ passes |
| Expression-to-SMT translation | Full Hoare logic VCGen | Direct AST expression walk | Contract expressions are simple comparisons/arithmetic; no loop invariant inference needed |

## Common Pitfalls

### Pitfall 1: Safety Level Name Collisions
**What goes wrong:** `.sil_4` could mean IEC 61508 SIL-4 (highest) or be confused with a user variable. Similarly, `.dal_a` might conflict with future enum variants.
**Why it happens:** Safety level names overlap across standards.
**How to avoid:** Use explicit standard prefixes in the DotIdent values: `.asil_d`, `.dal_a`, `.sil_4`. The pass validates against a known set. If a user writes `.asil_e` (invalid -- ASIL only goes to D), they get E2100.
**Warning signs:** Tests that use bare `.a` or `.4` as safety levels.

### Pitfall 2: Recursive Call Safety Violations
**What goes wrong:** Function A (ASIL-D) calls B (ASIL-C) which calls A -- is this a violation?
**Why it happens:** Cyclic call graphs make level enforcement ambiguous.
**How to avoid:** Safety check is per-call-site, not per-path. If A calls B, check A.level <= B.level. Recursion back to A is fine (A calls itself at same level). The check is local, not transitive through call chains.

### Pitfall 3: SMT-LIB2 Type Mapping Limitations
**What goes wrong:** Tallow's `String` type doesn't map cleanly to SMT-LIB2 theories. Contracts referencing string operations can't be verified.
**Why it happens:** SMT-LIB2 string theory (QF_S) is complex and many solvers have limited support.
**How to avoid:** Support only numeric types (Int, Real) and Bool in SMT export. Flag string-containing contracts as "not exportable to SMT" with W2101. Most safety-critical contracts are numeric anyway.
**Warning signs:** Users expecting `@ensures(result.len > 0)` to generate SMT.

### Pitfall 4: Build Profile Doesn't Exist Yet
**What goes wrong:** Tallow doesn't have a formal build profile system (debug/release/custom). Adding contract toggle needs a way to signal the profile.
**Why it happens:** Phase 25 always evaluates contracts; there's no conditional evaluation.
**How to avoid:** Use a simple mechanism: `tallow run --contracts=off` flag (default: on). In release builds via `tallow build --release`, contracts default to off unless `--contracts=on` is specified. This avoids needing a full build profile system.

### Pitfall 5: @downgrade Abuse
**What goes wrong:** Users add `@downgrade(reason: "needed")` on every cross-level call, defeating the safety purpose.
**Why it happens:** Mandatory reason string doesn't prevent lazy usage.
**How to avoid:** W2102 warning when a function has more than 3 @downgrade sites. This is informational -- the compiler can't judge intent, but excessive downgrades are suspicious. `tallow audit` can report downgrade density per module.

## Code Examples

### Safety Level Enum and Parsing

```rust
// safety_pass.rs

/// Unified safety level across DO-178C, ISO 26262, IEC 61508.
/// Lower number = higher safety requirement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SafetyLevel {
    Level0 = 0, // DAL-A / ASIL-D / SIL-4
    Level1 = 1, // DAL-B / ASIL-C / SIL-3
    Level2 = 2, // DAL-C / ASIL-B / SIL-2
    Level3 = 3, // DAL-D / ASIL-A / SIL-1
    Level4 = 4, // DAL-E / QM
    Unrestricted = 5, // No annotation
}

/// Map DotIdent string to SafetyLevel.
fn parse_safety_level(name: &str) -> Option<SafetyLevel> {
    match name {
        // DO-178C (avionics)
        "dal_a" => Some(SafetyLevel::Level0),
        "dal_b" => Some(SafetyLevel::Level1),
        "dal_c" => Some(SafetyLevel::Level2),
        "dal_d" => Some(SafetyLevel::Level3),
        "dal_e" => Some(SafetyLevel::Level4),
        // ISO 26262 (automotive)
        "asil_d" => Some(SafetyLevel::Level0),
        "asil_c" => Some(SafetyLevel::Level1),
        "asil_b" => Some(SafetyLevel::Level2),
        "asil_a" => Some(SafetyLevel::Level3),
        "qm"     => Some(SafetyLevel::Level4),
        // IEC 61508 (industrial)
        "sil_4"  => Some(SafetyLevel::Level0),
        "sil_3"  => Some(SafetyLevel::Level1),
        "sil_2"  => Some(SafetyLevel::Level2),
        "sil_1"  => Some(SafetyLevel::Level3),
        _ => None,
    }
}
```

### Safety Pass Call-Graph Validation

```rust
// Phase 2: Validate call graph
fn validate_fn_calls(&mut self, f: &FnDecl) {
    let caller_level = self.fn_safety_levels
        .get(&f.name)
        .copied()
        .unwrap_or(5); // Unrestricted

    let has_downgrade = f.annotations.iter().any(|a| a.name == "downgrade");

    // Walk function body looking for function calls
    for stmt in &f.body.stmts {
        self.check_stmt_calls(stmt, &f.name, caller_level, has_downgrade);
    }
}

fn check_call(&mut self, callee_name: &str, caller_name: &str,
              caller_level: u8, has_downgrade: bool, span: Span) {
    if let Some(&callee_level) = self.fn_safety_levels.get(callee_name) {
        if callee_level > caller_level && !has_downgrade {
            self.diags.push(Diagnostic::error(
                "E2101",
                format!(
                    "safety violation: `{}` (level {}) calls `{}` (level {}) — \
                     higher-safety code cannot call lower-safety code without @downgrade",
                    caller_name, caller_level, callee_name, callee_level
                ),
                span,
            ));
        }
    } else if caller_level < 5 {
        // Caller has safety annotation but callee doesn't
        self.diags.push(Diagnostic::warning(
            "W2100",
            format!(
                "`{}` (safety level {}) calls unannotated function `{}`",
                caller_name, caller_level, callee_name
            ),
            span,
        ));
    }
}
```

### SMT-LIB2 Export from Contract Expressions

```rust
// smt_export.rs

/// Generate SMT-LIB2 verification conditions for a function's contracts.
pub fn generate_smt(f: &FnDecl) -> String {
    let mut smt = String::new();
    smt.push_str(&format!("; Verification conditions for function: {}\n", f.name));
    smt.push_str("; Generated by Tallow compiler\n\n");

    // Determine logic based on param types
    let has_reals = f.params.iter().any(|p| is_real_type(&p.ty));
    let logic = if has_reals { "QF_LIRA" } else { "QF_LIA" };
    smt.push_str(&format!("(set-logic {})\n\n", logic));

    // Declare parameters
    for param in &f.params {
        let sort = tallow_type_to_smt_sort(&param.ty);
        if let Some(s) = sort {
            smt.push_str(&format!("(declare-const {} {})\n", param.name, s));
        }
    }

    // Declare result
    if let Some(ref ret_ty) = f.return_type {
        if let Some(s) = tallow_type_to_smt_sort(ret_ty) {
            smt.push_str(&format!("(declare-const result {})\n", s));
        }
    }
    smt.push('\n');

    // Assert preconditions
    for ann in &f.annotations {
        if ann.name == "requires" {
            if let Some(arg) = ann.args.first() {
                if arg.name.is_empty() {
                    smt.push_str(&format!("; Precondition: @requires\n"));
                    smt.push_str(&format!("(assert {})\n", expr_to_smt(&arg.value)));
                }
            }
        }
    }
    smt.push('\n');

    // Assert negated postconditions (check if violation possible)
    for ann in &f.annotations {
        if ann.name == "ensures" {
            if let Some(arg) = ann.args.first() {
                if arg.name.is_empty() {
                    smt.push_str("; Postcondition (negated for verification)\n");
                    smt.push_str(&format!("(assert (not {}))\n", expr_to_smt(&arg.value)));
                }
            }
        }
    }
    smt.push('\n');

    smt.push_str("(check-sat)\n");
    smt.push_str("; unsat = postcondition always holds given precondition\n");
    smt.push_str("; sat = counterexample exists (get-model shows it)\n");
    smt.push_str("(get-model)\n");

    smt
}

/// Convert Tallow expression to SMT-LIB2 S-expression.
fn expr_to_smt(expr: &Expr) -> String {
    match &expr.kind {
        ExprKind::IntLit(n) => {
            if *n < 0 { format!("(- {})", -n) } else { n.to_string() }
        }
        ExprKind::FloatLit(f) => format!("{:.6}", f),
        ExprKind::BoolLit(b) => if *b { "true" } else { "false" }.to_string(),
        ExprKind::Ident(name) => name.clone(),
        ExprKind::Binary { op, left, right } => {
            let smt_op = match op {
                BinOp::Add => "+", BinOp::Sub => "-",
                BinOp::Mul => "*", BinOp::Div => "div",
                BinOp::Eq => "=",  BinOp::Neq => "distinct",
                BinOp::Lt => "<",  BinOp::Lte => "<=",
                BinOp::Gt => ">",  BinOp::Gte => ">=",
                BinOp::And => "and", BinOp::Or => "or",
                _ => "unknown",
            };
            format!("({} {} {})", smt_op, expr_to_smt(left), expr_to_smt(right))
        }
        ExprKind::Unary { op, operand } => {
            let smt_op = match op {
                UnaryOp::Neg => "-", UnaryOp::Not => "not",
            };
            format!("({} {})", smt_op, expr_to_smt(operand))
        }
        ExprKind::FieldAccess { object, field } => {
            // self.field -> field (flattened for SMT)
            if let ExprKind::Ident(name) = &object.kind {
                if name == "self" { return field.clone(); }
            }
            format!("{}.{}", expr_to_smt(object), field)
        }
        _ => "unsupported".to_string(),
    }
}

fn tallow_type_to_smt_sort(ty: &TypeExpr) -> Option<&'static str> {
    match &ty.kind {
        TypeExprKind::Named(name) => match name.as_str() {
            "i32" | "i64" | "u32" | "u64" | "i128" | "isize" | "usize" => Some("Int"),
            "f32" | "f64" => Some("Real"),
            "bool" => Some("Bool"),
            _ => None, // Unsupported for SMT
        },
        _ => None,
    }
}
```

### Build Profile Contract Toggle

```rust
// In interp.rs, before evaluating @requires:
let contracts_enabled = self.config.contracts_enabled; // from CLI flag
if !contracts_enabled {
    // Skip contract evaluation in release mode
    // (unless --contracts=on was specified)
}

// In main.rs CLI:
// tallow run file.tl                    -> contracts ON (default)
// tallow run file.tl --contracts=off    -> contracts OFF
// tallow build --release file.tl        -> contracts OFF (default)
// tallow build --release --contracts=on -> contracts ON
```

### Tallow Usage Examples

```tallow
// Safety-critical function (ISO 26262 ASIL-D)
@safety_critical(level: .asil_d)
@requires(speed >= 0.0)
@ensures(result >= 0.0)
fn calculate_braking_distance(speed: f64, friction: f64) -> f64 {
    (speed * speed) / (2.0 * friction * 9.81)
}

// Lower safety level
@safety_critical(level: .asil_b)
fn log_telemetry(data: TelemetryPacket) {
    // This function CANNOT call calculate_braking_distance
    // because ASIL-B < ASIL-D would be a violation
    // (lower-safety calling higher-safety is fine; the reverse is not)
}

// Wait -- the rule is: higher-safety cannot DEPEND ON lower-safety.
// So ASIL-D function cannot call ASIL-B function.
// ASIL-B function CAN call ASIL-D function (using more-safe code is always ok).

// Explicit downgrade
@safety_critical(level: .asil_d)
@downgrade(reason: "telemetry logging is non-critical auxiliary operation")
fn critical_with_logging(speed: f64) -> f64 {
    let dist = calculate_braking_distance(speed, 0.7)
    log_telemetry(make_packet(dist))  // Allowed due to @downgrade
    dist
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Manual contract checking | Dafny/SPARK compile-time SMT verification | 2012+ (Dafny), 2014+ (SPARK 2014) | Automated verification now mainstream for safety-critical |
| Runtime-only assertions | C++26 Contracts (P2900R10) | 2024-2025 | Systems languages adding contract annotations |
| Standard-specific safety tools | Unified lattice approach | Emerging | Cross-standard safety analysis enables reuse |
| Manual SMT encoding | Auto VC generation (Boogie, Why3) | 2010+ | Automatic VC generation is standard practice |
| Paper-based safety cases | Tool-supported (ASCE, AdvoCATE) | 2015+ | Safety case management increasingly automated |

## Open Questions

1. **Should @downgrade be per-call-site or per-function?**
   - What we know: Per-function is simpler (one annotation covers all calls). Per-call-site is more precise.
   - What's unclear: Which granularity is practical for real safety-critical code?
   - Recommendation: Start with per-function @downgrade. Per-call-site can be added later as `@downgrade_call(target: "fn_name", reason: "...")`.

2. **SMT-LIB2 theory selection**
   - What we know: QF_LIA (integer arithmetic), QF_LRA (real arithmetic), QF_LIRA (mixed) cover numeric contracts.
   - What's unclear: Should Tallow auto-select or let users override?
   - Recommendation: Auto-select based on parameter types. QF_LIA if all Int, QF_LRA if any Real, QF_LIRA if mixed. No user override needed initially.

3. **Cross-standard level mapping precision**
   - What we know: DAL-A/ASIL-D/SIL-4 are roughly equivalent in criticality but standards differ in specifics.
   - What's unclear: Is the mapping too coarse? Should we prevent mixing standards in the same project?
   - Recommendation: Allow mixing but emit W2103 when functions in the same call graph use different standards (e.g., one uses .asil_d, another uses .dal_a). The numeric level comparison still works.

4. **Invariant SMT export**
   - What we know: @invariant applies to struct methods and references self.fields.
   - What's unclear: How to encode struct fields in SMT-LIB2 without a full heap model.
   - Recommendation: Export invariants as separate SMT files with self.fields declared as constants. This verifies the invariant's logical consistency but not that the method maintains it (that requires full VCGen with weakest precondition calculus, which is out of scope).

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust #[test] with inline module pattern |
| Config file | None -- standard `cargo test` |
| Quick run command | `cargo test safety_pass smt_export -- --nocapture` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test` |

### Phase Requirements -> Test Map

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| FCON-01 | requires/ensures/invariant parse and validate | unit | `cargo test contract_pass -- --nocapture` | Yes (Phase 25) |
| FCON-02 | Contract expressions support arithmetic/comparison | unit | `cargo test contract_pass -- --nocapture` | Yes (Phase 25) |
| FCON-03 | Runtime contract violations produce clear errors | integration | `cargo test interp_contract -- --nocapture` | Partial (Phase 25) |
| FCON-04 | Contracts compose across calls | integration | `cargo test interp_contract_compose -- --nocapture` | No -- Wave 0 |
| FCON-05 | SMT-LIB2 export generates valid Z3 input | unit | `cargo test smt_export -- --nocapture` | No -- Wave 0 |
| FCON-06 | `tallow verify` CLI command works | integration | `cargo test verify_command -- --nocapture` | No -- Wave 0 |
| SAFE-01 | @safety_critical parses and validates levels | unit | `cargo test safety_pass -- --nocapture` | No -- Wave 0 |
| SAFE-02 | Safety lattice prevents cross-level calls | unit | `cargo test safety_pass -- --nocapture` | No -- Wave 0 |
| SAFE-03 | DO-178C DAL ordering enforced | unit | `cargo test safety_pass_dal -- --nocapture` | No -- Wave 0 |
| SAFE-04 | Build profile toggles runtime assertions | integration | `cargo test contract_profile -- --nocapture` | No -- Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test safety_pass smt_export contract_pass -- --nocapture`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] `src/safety_pass.rs` -- new file, covers SAFE-01 through SAFE-03
- [ ] `src/smt_export.rs` -- new file, covers FCON-05, FCON-06
- [ ] Build profile toggle in interp.rs -- covers SAFE-04
- [ ] `tallow verify` CLI command in main.rs -- covers FCON-06

## Sources

### Primary (HIGH confidence)
- Tallow codebase: `src/contract_pass.rs` -- existing Phase 25 contract validation (E1300-E1306)
- Tallow codebase: `src/interp.rs` lines 4426-4502 -- existing runtime contract evaluation
- Tallow codebase: `src/ai_act_pass.rs`, `src/cra_pass.rs`, `src/nis2_pass.rs` -- proven annotation pass patterns
- [DO-178C DAL Levels Explained](https://www.heraklet.com/do-178c-dal-levels-explained) -- DAL-A through DAL-E definitions and ordering
- [ISO 26262 ASIL Wikipedia](https://en.wikipedia.org/wiki/Automotive_Safety_Integrity_Level) -- ASIL-A through ASIL-D definitions and decomposition rules
- [IEC 61508 SIL Guide](https://www.perforce.com/blog/qac/what-iec-61508-safety-integrity-levels-sils) -- SIL-1 through SIL-4 definitions
- [SMT-LIB Standard](https://smt-lib.org/examples.shtml) -- SMT-LIB2 format specification and examples
- [Z3 Guide Basic Commands](https://microsoft.github.io/z3guide/docs/logic/basiccommands/) -- declare-const, assert, check-sat, get-model

### Secondary (MEDIUM confidence)
- [Dafny Program Verifier](https://dafny.org/) -- VCGen approach: contracts -> Boogie -> SMT
- [Solidity SMTChecker](https://docs.soliditylang.org/en/latest/smtchecker.html) -- practical SMT verification in a compiler
- [Programming Z3](https://theory.stanford.edu/~nikolaj/programmingz3.html) -- Z3 programming patterns

### Tertiary (LOW confidence)
- Cross-standard safety level equivalence (DAL-A ~ ASIL-D ~ SIL-4) -- widely accepted but informal; no official cross-standard mapping document exists

## Metadata

**Confidence breakdown:**
- Contract syntax (FCON-01..04): HIGH -- already implemented in Phase 25, verified working
- SMT-LIB2 export (FCON-05..06): HIGH -- SMT-LIB2 is a well-documented text format; expression-to-S-expression translation is straightforward
- Safety levels (SAFE-01..03): HIGH -- standards are well-defined with clear numeric ordering; pass follows proven codebase pattern
- Build profile toggle (SAFE-04): HIGH -- simple boolean flag in interpreter

**Research date:** 2026-03-17
**Valid until:** 2026-04-17 (stable domain -- safety standards don't change frequently)
