# Phase 37: SAST & Taint Analysis - Research

**Researched:** 2026-03-17
**Domain:** Compiler-enforced taint tracking, injection prevention, SARIF output
**Confidence:** HIGH

## Summary

Phase 37 adds interprocedural taint analysis to the Tallow compiler, making SQL injection (CWE-89), XSS (CWE-79), command injection (CWE-78), path traversal (CWE-22), and unsafe deserialization (CWE-502) into compile-time type errors. The core mechanism is an `Untrusted<T>` wrapper type (similar to existing `Private<T>`/`Secret<T>`/`Consent<T>`) that taints all values originating from external sources. Tainted values cannot reach sensitive sinks (SQL execution, shell commands, filesystem paths, HTML output) without passing through an `@sanitizer`-annotated function.

The implementation builds directly on Tallow's existing wrapper type infrastructure (`Type::Private`, `Type::Secret`, `Type::Trusted`, `Type::Unverified` in typeck.rs) and the two-phase collect-then-validate compiler pass pattern used by `ConstTimePass`, `SandboxPass`, `OpsecPass`, and all other security passes. SARIF 2.1.0 JSON output enables CI/CD integration. CWE cross-references on all error codes enable SAST tool interoperability.

**Primary recommendation:** Implement as three compiler passes: (1) `TaintPass` for source-sink-sanitizer framework with `Untrusted<T>` type, (2) injection-specific passes (`SQLQuery` parameterized type, `JailedPath` type, `@unsafe_shell` annotation), (3) interprocedural analysis + SARIF emitter + CWE mapping on existing error codes. Use error code range **E21xx** (next available after E20xx NIS2).

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| SAST-01 | `Source<T>` / `Sink<T>` type qualifiers — compiler tracks untrusted data flow | Untrusted<T> wrapper type in typeck.rs Type enum; TaintPass two-phase collect+validate; taint propagation through let/var/assignment |
| SAST-02 | `@sanitizer` annotation marks taint-breaking sanitization points | Annotation infrastructure in ast.rs; same pattern as @constant_time/@sandbox; converts Untrusted<T> to T |
| SAST-03 | `TaintTracker.analyze(function)` — interprocedural taint analysis | Call graph construction from AST Item::Fn + Item::Impl; cross-function taint propagation via function signature analysis |
| SAST-04 | `SqlInjection.check(query)` — SQL injection prevention | SQLQuery parameterized type prevents string concatenation; Binary{op:Add} on Untrusted + SQL context = E2103 |
| SAST-05 | `XssCheck.validate(output)` — XSS prevention | Untrusted<String> cannot reach html.* output sinks without @sanitizer; E2104 |
| SAST-06 | `CmdInjection.check(command)` — command injection prevention | @unsafe_shell annotation required on functions calling process.exec/process.run with tainted args; E2105 |
| SAST-07 | `PathTraversal.check(path)` — path traversal prevention | JailedPath type with compile-time root restriction; Untrusted<String> cannot be used as fs.read_file/write_file path; E2106 |
| SAST-08 | `DeserializationCheck.validate(input)` — unsafe deserialization | Untrusted<Bytes> requires schema validation before json.parse/deserialize; E2107 |
</phase_requirements>

## Standard Stack

### Core

| Component | Implementation | Purpose | Why Standard |
|-----------|---------------|---------|--------------|
| `Type::Untrusted(Box<Type>)` | New variant in typeck.rs | Wrapper type for tainted data | Matches existing Private/Secret/Consent/Erasable wrapper pattern |
| `TaintPass` | New file: sast_pass.rs | Source/sink/sanitizer enforcement | Two-phase collect+validate (same as ConstTimePass, SandboxPass) |
| `@sanitizer` annotation | ast.rs Annotation | Marks taint-breaking functions | Same annotation infrastructure as @constant_time, @sandbox |
| `@unsafe_shell` annotation | ast.rs Annotation | Required for shell exec with taint | Same pattern as @sandbox for dangerous operations |
| SARIF 2.1.0 JSON | serde_json (already in deps) | CI/CD integration output | OASIS standard, GitHub/GitLab/Azure DevOps native support |

### Supporting

| Component | Implementation | Purpose | When to Use |
|-----------|---------------|---------|-------------|
| `SQLQuery` type | Named type with parameterized enforcement | Prevents SQL string concatenation | Any function building SQL queries |
| `JailedPath` type | Named type with root restriction | Prevents path traversal | Any function constructing filesystem paths from user input |
| CWE mapping table | Static const in sast_pass.rs | Cross-reference error codes to CWE IDs | All SAST error diagnostics |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| New `Untrusted<T>` type | Reuse existing `Unverified<T>` | Unverified is for trust provenance (agent data), not security taint -- different semantics |
| Single sast_pass.rs | Separate taint_pass.rs + injection_pass.rs | Single file keeps all SAST logic colocated, typical pass is 400-1000 lines |
| SARIF via external crate | Hand-build JSON with serde_json | serde_json already in deps; SARIF schema is simple enough for manual construction |

## Architecture Patterns

### Recommended File Structure

```
src/
├── sast_pass.rs           # Main taint analysis pass (E21xx errors)
├── typeck.rs              # Add Type::Untrusted(Box<Type>) variant
├── ast.rs                 # (no changes needed -- existing Annotation works)
├── main.rs                # Wire SastPass into Phase 23 slot
├── interp.rs              # Runtime: SQLQuery, JailedPath, @sanitizer dispatch
├── lib.rs                 # pub mod sast_pass;
└── tests/fixtures/
    ├── sast_taint.tl      # Taint flow test fixtures
    └── sast_injection.tl  # Injection prevention test fixtures
```

### Pattern 1: Untrusted<T> Wrapper Type (Type System Extension)

**What:** Add `Type::Untrusted(Box<Type>)` to the Type enum, following the exact same pattern as `Type::Private`, `Type::Secret`, `Type::Consent`, `Type::Erasable`.

**When to use:** All external data sources (fetch responses, user input, request params, deserialized data).

**Implementation in typeck.rs:**
```rust
// In the Type enum:
Untrusted(Box<Type>),    // Data from external source, requires @sanitizer before reaching sinks

// In impl Type:
pub fn is_untrusted(&self) -> bool {
    matches!(self, Type::Untrusted(_))
}

pub fn strip_untrusted(&self) -> &Type {
    match self {
        Type::Untrusted(inner) => inner,
        other => other,
    }
}
```

**TypeExpr resolution in TypeChecker::resolve_type():**
```rust
"Untrusted" => {
    // Untrusted<T> -- like Result<T>, single generic param
    if let TypeExprKind::Generic { args, .. } = &ty.kind {
        if args.len() == 1 {
            let inner = self.resolve_type(&args[0]);
            return Type::Untrusted(Box::new(inner));
        }
    }
    Type::Untrusted(Box::new(Type::Unknown))
}
```

### Pattern 2: Two-Phase Taint Pass (Compiler Pass)

**What:** Phase 1 collects all sources (functions returning Untrusted), sinks (functions consuming data in dangerous ways), and sanitizers (@sanitizer annotated functions). Phase 2 walks each function body tracking taint propagation and flagging violations.

**When to use:** This is the core SAST pass.

**Structure (following ConstTimePass pattern):**
```rust
pub struct SastPass<'a> {
    program: &'a Program,
    env: &'a TypeEnv,
    pub diags: Diagnostics,
    // Phase 1 data:
    sources: HashSet<String>,      // Functions that return Untrusted<T>
    sinks: HashMap<String, SinkKind>,  // Dangerous function names -> sink category
    sanitizers: HashSet<String>,   // @sanitizer annotated functions
}

enum SinkKind {
    Sql,        // db.query, db.execute -- CWE-89
    Html,       // html output sinks -- CWE-79
    Shell,      // process.exec, process.run -- CWE-78
    Path,       // fs.read_file, fs.write_file -- CWE-22
    Deserialize, // json.parse from Untrusted<Bytes> -- CWE-502
}
```

### Pattern 3: Taint Propagation via Variable Tracking

**What:** Track tainted variables through assignments, function calls, and data flow. When a tainted value is assigned to a new variable, that variable becomes tainted. When a tainted value reaches a sink without passing through a sanitizer, emit an error.

**When to use:** Inside Phase 2 of the taint pass.

**Key propagation rules:**
```
1. let x = untrusted_source()  => x is tainted
2. let y = x                    => y is tainted (if x is tainted)
3. let z = x + "suffix"         => z is tainted (any tainted operand taints result)
4. let w = sanitize(x)          => w is NOT tainted (sanitizer breaks taint)
5. let v = x.method()           => v is tainted (unless method is @sanitizer)
6. db.query(x)                  => ERROR: tainted x reaches SQL sink
7. db.query(sanitize(x))        => OK: sanitizer broke the taint chain
```

### Pattern 4: Interprocedural Analysis (Call Graph)

**What:** Build a function call graph from the AST. For each function, determine if its return value carries taint (any tainted value flows to a return statement). Propagate this information to callers.

**When to use:** Phase 1 of the taint pass -- required for SAST-03.

**Approach:**
```
1. For each Item::Fn, collect:
   - Parameters that are Untrusted<T>
   - Return type (if Untrusted<T>)
   - Functions called in body
2. Build adjacency list: caller -> [callees]
3. For each function with tainted params:
   - Walk body tracking taint
   - If taint reaches return statement, mark function as "taint-returning"
4. Propagate: if function A calls function B which is taint-returning,
   the result of that call in A is tainted
```

### Pattern 5: SARIF 2.1.0 Output

**What:** Generate SARIF JSON from diagnostics for CI/CD integration.

**When to use:** `tallow sast` CLI command output.

**SARIF structure:**
```json
{
  "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
  "version": "2.1.0",
  "runs": [{
    "tool": {
      "driver": {
        "name": "tallow-sast",
        "version": "0.4.0",
        "rules": [
          {
            "id": "E2100",
            "name": "TaintedSinkAccess",
            "helpUri": "https://cwe.mitre.org/data/definitions/89.html",
            "properties": { "cwe": "CWE-89" }
          }
        ]
      }
    },
    "results": [
      {
        "ruleId": "E2100",
        "message": { "text": "untrusted value reaches SQL sink without sanitization" },
        "locations": [{
          "physicalLocation": {
            "artifactLocation": { "uri": "src/main.tl" },
            "region": { "startLine": 12, "startColumn": 5 }
          }
        }]
      }
    ]
  }]
}
```

### Anti-Patterns to Avoid

- **Over-tainting:** Do NOT taint values derived from constants, literals, or compile-time-known data. Only external sources introduce taint.
- **False positives on method chains:** `x.to_upper().trim()` on a tainted x should preserve taint, but `.len()` on a tainted string produces an integer -- integers are NOT taint-propagating for SQL/XSS (though they could be for command injection via `process.exec("cmd " + x.len())`). Keep taint for string-derived operations, strip for numeric coercions.
- **Ignoring implicit flows:** Tallow's SAST is explicit taint tracking (data flow), not implicit flow (control flow). We do NOT track `if tainted { x = 1 } else { x = 2 }` -- that's information flow analysis, which is Phase 46 territory with MetaPrivate<T>.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| SARIF JSON | Custom serialization | serde_json with manual struct fields | serde_json already in deps, SARIF is straightforward JSON |
| SQL parameterization | Custom SQL parser | Pattern-matching on Binary{op:Add} involving SQL context | Full SQL parsing is massive scope; detecting string concat into SQL context is sufficient |
| Path jail enforcement | OS-level chroot | Type-system restriction on JailedPath | Compile-time is better than runtime; matches Tallow philosophy |
| CWE database | External CWE API | Static lookup table | Only ~10 CWE IDs needed; stable identifiers |
| Call graph | External analysis tool | AST walking with HashMap<String, Vec<String>> | Tallow programs are single-module; simple adjacency list suffices |

**Key insight:** SAST in a compiler is fundamentally about type-system enforcement, not pattern matching on strings. By making taint a type wrapper, the compiler's existing type-checking infrastructure does most of the work. The pass itself only needs to track propagation through assignments and flag sink violations.

## Common Pitfalls

### Pitfall 1: Taint Escape via Generic Functions
**What goes wrong:** A generic function `fn identity<T>(x: T) -> T { x }` could launder tainted data if taint isn't propagated through generic type parameters.
**Why it happens:** Generic type resolution strips wrapper types.
**How to avoid:** When resolving generic calls, if the input arg is `Untrusted<T>`, the return is `Untrusted<T>` regardless of the generic signature. Same approach used for `Private<T>` propagation.
**Warning signs:** Tests pass for direct taint but fail for taint-through-generic.

### Pitfall 2: False Positives on Constant Strings
**What goes wrong:** `db.query("SELECT * FROM users WHERE id = 1")` flagged as SQL injection because the pass doesn't distinguish string literals from tainted strings.
**Why it happens:** Treating all strings equally instead of tracking origin.
**How to avoid:** String literals (ExprKind::StringLit) are NEVER tainted. Only values from external sources (fetch, request params, function params typed as Untrusted<T>) introduce taint.
**Warning signs:** Every db.query call generates a warning even with hardcoded queries.

### Pitfall 3: Taint Not Tracked Through Struct Fields
**What goes wrong:** `struct Req { body: String }; let r = get_request(); let b = r.body;` -- `b` should be tainted if `r` is tainted, but field access doesn't propagate.
**Why it happens:** FieldAccess on a tainted struct doesn't automatically taint the extracted field.
**How to avoid:** If the object of a FieldAccess is in the tainted set, the result is tainted. Add FieldAccess to the taint propagation rules.
**Warning signs:** Taint lost when accessing fields of structs returned from external sources.

### Pitfall 4: @sanitizer Without Validation
**What goes wrong:** Developer marks any function as @sanitizer without actually sanitizing, creating a false sense of security.
**Why it happens:** @sanitizer is a trust annotation -- the compiler trusts the developer.
**How to avoid:** This is by design (same as @constant_time trusting allowlisted methods). Add a W21xx warning suggesting manual review of @sanitizer functions. The compiler cannot verify sanitization correctness, only that the annotation exists.
**Warning signs:** N/A -- this is a known limitation documented in SARIF output.

### Pitfall 5: Interprocedural Analysis Performance
**What goes wrong:** Analyzing call graphs in large programs causes compile time to explode.
**Why it happens:** Naive interprocedural analysis is O(n^2) in program size.
**How to avoid:** Limit analysis depth (e.g., max 5 call levels). Functions without Untrusted params and not calling sources can be skipped entirely. Most Tallow programs are <10K lines.
**Warning signs:** Compile time increases dramatically with program size.

## Code Examples

### Source/Sink/Sanitizer Framework
```nx
// Source: Tallow SAST design

// TAINT SOURCE: fetch() returns Untrusted<Response>
let resp = fetch("https://api.example.com/data")  // resp is Untrusted<Response>
let body = resp.text()                              // body is Untrusted<String>

// TAINT SINK: db.query() is a SQL sink
db.query(body)                                      // E2100: untrusted value reaches SQL sink

// SANITIZER: @sanitizer annotation breaks taint
@sanitizer(sink: .sql, cwe: "CWE-89")
fn sanitize_sql(input: Untrusted<String>) -> String {
    input.replace("'", "''")  // escape SQL quotes
}

let safe = sanitize_sql(body)                       // safe is String (not Untrusted)
db.query(safe)                                      // OK: sanitized
```

### SQLQuery Parameterized Type
```nx
// Source: Tallow SAST design

// WRONG: String concatenation into SQL
let query = "SELECT * FROM users WHERE name = '" + user_input + "'"
db.query(query)  // E2103: string concatenation into SQL context

// RIGHT: Parameterized query
let query = SQLQuery.new("SELECT * FROM users WHERE name = ?", [user_input])
db.execute(query)  // OK: parameterized, immune to injection
```

### JailedPath Type
```nx
// Source: Tallow SAST design

// WRONG: User input as path
let path = "/data/" + user_input
fs.read_file(path)  // E2106: untrusted path may traverse directories

// RIGHT: Jailed path
let jailed = JailedPath.new("/data/", user_input)  // strips ../ at construction
fs.read_file(jailed.resolve())  // OK: path is jail-restricted
```

### @unsafe_shell Annotation
```nx
// Source: Tallow SAST design

// WRONG: Shell execution without annotation
fn run_command(cmd: String) {
    process.exec(cmd)  // E2105: shell execution with potentially tainted argument
}

// RIGHT: Explicit acknowledgment
@unsafe_shell(reason: "user-provided command in admin tool")
fn run_admin_command(cmd: Untrusted<String>) {
    let safe = validate_command(cmd)  // @sanitizer
    process.exec(safe)
}
```

## Error Code Design

| Code | Severity | CWE | Description |
|------|----------|-----|-------------|
| E2100 | error | CWE-89 | Untrusted value reaches SQL sink without @sanitizer |
| E2101 | error | CWE-79 | Untrusted value reaches HTML output sink without @sanitizer |
| E2102 | error | CWE-78 | Untrusted value reaches shell execution sink without @unsafe_shell |
| E2103 | error | CWE-89 | String concatenation into SQL query context |
| E2104 | error | CWE-79 | Untrusted value in string interpolation sent to HTML sink |
| E2105 | error | CWE-78 | process.exec/process.run called without @unsafe_shell annotation |
| E2106 | error | CWE-22 | Untrusted value used as filesystem path (path traversal) |
| E2107 | error | CWE-502 | Untrusted bytes deserialized without schema validation |
| E2108 | error | - | Missing @sanitizer: function processes Untrusted<T> but not annotated |
| W2100 | warning | - | @sanitizer function should be manually reviewed for correctness |
| W2101 | warning | - | Function receives Untrusted<T> parameter but does not sanitize or propagate |

## Taint Source/Sink Classification

### Sources (introduce Untrusted<T>)
| Source | Returns | Rationale |
|--------|---------|-----------|
| `fetch(url)` | `Untrusted<Response>` | External HTTP response |
| `http.Server` request handlers | `Untrusted<Request>` | Client-provided HTTP request |
| `fs.read_file(path)` (when path is user-derived) | Context-dependent | File contents from user-specified path |
| Function params typed as `Untrusted<T>` | `Untrusted<T>` | Explicit taint declaration |
| `json.parse(untrusted_bytes)` | `Untrusted<T>` | Deserialized external data |
| Environment variables via `env.get()` | `Untrusted<String>` | External environment |

### Sinks (consume data dangerously)
| Sink | Category | CWE |
|------|----------|-----|
| `db.query(string)` / `db.execute(string)` | SQL | CWE-89 |
| `html.render(string)` / response body in http.Server | HTML/XSS | CWE-79 |
| `process.exec(string)` / `process.run(string)` | Shell | CWE-78 |
| `fs.read_file(path)` / `fs.write_file(path, ...)` | Path | CWE-22 |
| `json.parse(bytes)` without schema | Deserialization | CWE-502 |

### Sanitizers (break taint chain)
| Method | Sink Category | What It Does |
|--------|--------------|--------------|
| `@sanitizer(sink: .sql)` | SQL | Developer-attested SQL sanitization |
| `@sanitizer(sink: .html)` | HTML | Developer-attested HTML escaping |
| `@sanitizer(sink: .shell)` | Shell | Developer-attested command validation |
| `@sanitizer(sink: .path)` | Path | Developer-attested path validation |
| `SQLQuery.new(template, params)` | SQL | Built-in parameterization (auto-sanitizer) |
| `JailedPath.new(root, relative)` | Path | Built-in path restriction (auto-sanitizer) |
| `html.escape(string)` | HTML | Built-in HTML entity escaping |

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Runtime SQL escaping | Compile-time parameterized types (sqlx) | 2020+ | Eliminates entire class of runtime vulnerabilities |
| WAF-based XSS filtering | Type-safe HTML templating (Yew, Leptos) | 2022+ | XSS becomes impossible, not just filtered |
| Runtime path validation | Capability-based path restriction | 2023+ | Path traversal eliminated at type level |
| SAST as external tool (Semgrep, CodeQL) | SAST built into compiler | Emerging (Tallow) | Zero-config, zero false negatives on tracked patterns |

**Deprecated/outdated:**
- Manual SQL escaping with `mysql_real_escape_string` equivalent -- parameterized queries are strictly superior
- Regex-based XSS filtering -- always bypassable; HTML entity escaping or typed templates are correct
- Chroot-based path jailing -- OS-level mechanism; type-system restriction is compile-time and portable

## Open Questions

1. **Should `env.get()` always return `Untrusted<String>`?**
   - What we know: Environment variables are external input, often attacker-controlled in container environments
   - What's unclear: This could cause excessive taint in programs that use env vars for configuration
   - Recommendation: YES, treat as tainted. Configuration should use `config.parse()` with schema validation which acts as a sanitizer.

2. **How deep should interprocedural analysis go?**
   - What we know: Full interprocedural analysis is undecidable in general; practical tools limit depth
   - What's unclear: What depth suffices for Tallow programs (typically <10K lines)
   - Recommendation: Limit to 5 call levels. Functions beyond that depth get W2101 warning suggesting explicit Untrusted<T> annotation on params.

3. **Should taint propagate through closures?**
   - What we know: Closures capture variables from enclosing scope
   - What's unclear: Whether closure bodies should be analyzed inline or as separate functions
   - Recommendation: Analyze inline (closures are syntactic sugar for anonymous functions in Tallow). If a captured variable is tainted, the closure body inherits that taint.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust #[test] with inline Tallow source (same as all passes) |
| Config file | Cargo.toml (existing) |
| Quick run command | `cargo test sast_pass --lib -- --test-threads=1` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test --lib` |

### Phase Requirements -> Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| SAST-01 | Untrusted<T> source/sink tracking | unit | `cargo test sast_pass::tests::untrusted_reaches_sink_e2100 -x` | Wave 0 |
| SAST-02 | @sanitizer breaks taint chain | unit | `cargo test sast_pass::tests::sanitizer_breaks_taint -x` | Wave 0 |
| SAST-03 | Interprocedural taint flow | unit | `cargo test sast_pass::tests::interprocedural_taint -x` | Wave 0 |
| SAST-04 | SQL injection prevention | unit | `cargo test sast_pass::tests::sql_concat_e2103 -x` | Wave 0 |
| SAST-05 | XSS prevention | unit | `cargo test sast_pass::tests::xss_untrusted_html_e2101 -x` | Wave 0 |
| SAST-06 | Command injection prevention | unit | `cargo test sast_pass::tests::cmd_injection_e2105 -x` | Wave 0 |
| SAST-07 | Path traversal prevention | unit | `cargo test sast_pass::tests::path_traversal_e2106 -x` | Wave 0 |
| SAST-08 | Deserialization check | unit | `cargo test sast_pass::tests::deser_untrusted_e2107 -x` | Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test sast_pass --lib`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test --lib`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] `src/sast_pass.rs` -- new file, all SAST-01 through SAST-08 tests
- [ ] `Type::Untrusted` variant in `src/typeck.rs`
- [ ] `Untrusted` resolution in TypeChecker::resolve_type()
- [ ] `pub mod sast_pass;` in `src/lib.rs`
- [ ] SastPass wired into main.rs compilation pipeline

## Implementation Size Estimates

| Component | Estimated Lines | Complexity |
|-----------|----------------|------------|
| Type::Untrusted in typeck.rs | ~30 | Low -- follows existing wrapper pattern |
| SastPass Phase 1 (collect) | ~150 | Medium -- source/sink/sanitizer classification |
| SastPass Phase 2 (validate) | ~300 | Medium -- taint propagation through stmts/exprs |
| Interprocedural call graph | ~100 | Medium -- HashMap adjacency list |
| SQLQuery/JailedPath types | ~80 | Low -- interpreter dispatch additions |
| @unsafe_shell validation | ~50 | Low -- annotation check pattern |
| SARIF output | ~120 | Low -- serde_json manual JSON construction |
| CWE mapping table | ~30 | Trivial -- static const array |
| Tests | ~400 | Medium -- one per error code + happy paths |
| **Total** | **~1,260** | **Medium overall** |

## Sources

### Primary (HIGH confidence)
- Tallow codebase: `src/typeck.rs` -- Type enum with wrapper types (Private, Secret, Consent, Erasable, Trusted, Unverified)
- Tallow codebase: `src/consttime_pass.rs` -- Two-phase taint propagation pattern (closest existing analogue)
- Tallow codebase: `src/privacy_pass.rs` -- Privacy flow analysis (sink detection for print/log/serialize)
- Tallow codebase: `src/sandbox_pass.rs` -- Annotation validation pattern
- Tallow codebase: `src/main.rs` -- Compiler pass wiring (Phase 4-22 sequence)
- SARIF 2.1.0 specification (OASIS standard, TC document SARIF-v2.1.0-OS)
- CWE/MITRE: CWE-89 (SQLi), CWE-79 (XSS), CWE-78 (OS Cmd Injection), CWE-22 (Path Traversal), CWE-502 (Deserialization)

### Secondary (MEDIUM confidence)
- Rust sqlx crate -- compile-time SQL query verification pattern
- Semgrep/CodeQL -- SAST tool SARIF output patterns
- OWASP Top 10 2021 -- injection vulnerability classification

### Tertiary (LOW confidence)
- None -- all findings verified against codebase or well-established standards

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- all components use existing Tallow patterns directly
- Architecture: HIGH -- two-phase pass pattern is proven across 15+ existing passes
- Pitfalls: HIGH -- derived from studying consttime_pass taint propagation behavior
- CWE mapping: HIGH -- stable identifiers, unchanged for years
- SARIF output: MEDIUM -- format is well-known but integration with tallow CLI needs implementation

**Research date:** 2026-03-17
**Valid until:** 2026-06-17 (stable domain, no fast-moving dependencies)
