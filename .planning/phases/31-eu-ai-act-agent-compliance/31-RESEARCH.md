# Phase 31: EU AI Act Agent Compliance - Research

**Researched:** 2026-03-17
**Domain:** EU AI Act (Regulation 2024/1689) -- risk management, logging, transparency, human oversight, model provenance for AI agent systems
**Confidence:** HIGH

## Summary

Phase 31 extends Tallow's existing `@ai_risk_level` annotation system (Phase 25, `src/ai_act_pass.rs`) into a comprehensive EU AI Act compliance framework covering the five core obligations for high-risk AI systems: Art.9 risk management, Art.12 record-keeping, Art.13 transparency, Art.14 human oversight, and Annex IV model provenance documentation. The existing pass validates risk level classification and required fields but lacks runtime enforcement -- it has no logging, no transparency generation, no human gate mechanism, and no provenance tracking.

The implementation splits into three plans: (1) Replace the current `@ai_risk_level` pass with a richer `@ai_system` annotation that captures risk classification and Art.9 risk management declarations; (2) Add Art.12 inference logging via interpreter sentinels, Art.13 transparency via an `@explainable` annotation, and Art.14 human oversight via a `@requires_human_approval` gate; (3) Model provenance tracking linking training data to model to deployment with cryptographic attestation, plus a `tallow audit --ai-act` report generator.

All implementations follow established patterns: compiler passes follow the `AiActPass`/`CraPass` struct pattern, interpreter types follow the `DoraCitIncident` sentinel pattern, and audit reports follow the `run_dora_audit()` pattern in `main.rs`. Zero new dependencies required.

**Primary recommendation:** Evolve `src/ai_act_pass.rs` in-place (it already owns the E14xx error code range), add `AiInferenceLog` and `ModelProvenance` interpreter sentinels, add `@explainable` and `@requires_human_approval` annotation validation, and extend `tallow audit` with `--ai-act` flag.

<phase_requirements>
## Phase Requirements

The roadmap specifies "AIAC-01 through AIAC-08" but these IDs are not yet defined in REQUIREMENTS.md. Based on the phase goal, success criteria, and plan descriptions, the requirements map as follows:

| ID | Description | Research Support |
|----|-------------|-----------------|
| AIAC-01 | `@ai_system(risk: .high, art9: true)` annotation triggers mandatory risk management documentation | Evolve existing `@ai_risk_level` pass to `@ai_system` with richer fields; validate Art.9 required sub-fields (risk_assessment, mitigation_measures, testing_metrics, residual_risk_acceptance) |
| AIAC-02 | Art.9 risk management system declarations validated at compile time | `@ai_system` pass validates that high-risk systems have `art9: true` and all Art.9 sub-fields present; E14xx error codes for missing fields |
| AIAC-03 | Art.12 logging captures all inference inputs/outputs with retention and tamper-evidence | `AiInferenceLog` interpreter sentinel with `log_inference(system_id, input, output)` and `verify_log(log)` methods; uses existing Merkle audit pattern from Phase 24 |
| AIAC-04 | `@explainable` annotation requires decision explanation generation for Art.13 transparency | New annotation validated in `ai_act_pass.rs`; functions with `@explainable` must return a struct containing an `explanation` field or call an explanation-generating function |
| AIAC-05 | `@requires_human_approval` gate blocks autonomous high-risk decisions per Art.14 | New annotation validated in `ai_act_pass.rs`; functions with this annotation must include a `HumanApproval.request()` call before returning; compile error if omitted |
| AIAC-06 | Human oversight measures include stop/override capability per Art.14(4) | `@requires_human_approval` pass validates that annotated functions have accessible override/stop mechanisms (parameterized or via approval gate) |
| AIAC-07 | Model provenance tracking links training data -> model -> deployment with cryptographic attestation | `ModelProvenance` interpreter sentinel with `ModelProvenance.create(model_id, training_data, pipeline)` producing BLAKE3-attested provenance chain |
| AIAC-08 | `tallow audit --ai-act` generates EU AI Act compliance report | Report covers: system inventory with risk classifications, Art.9 risk management status, Art.12 logging status, Art.13 transparency status, Art.14 human oversight status, model provenance status |
</phase_requirements>

## Standard Stack

### Core (No New Dependencies)

| Component | Implementation | Purpose |
|-----------|---------------|---------|
| `src/ai_act_pass.rs` | Extended in-place | Evolve from `@ai_risk_level` to `@ai_system` + `@explainable` + `@requires_human_approval` validation |
| `src/interp.rs` | Extended | `AiInferenceLog` and `ModelProvenance` type sentinels |
| `src/main.rs` | Extended | `--ai-act` audit flag, `AiSystemPass` integration, report generation |
| `src/lib.rs` | Already registered | `pub mod ai_act_pass;` already exists |
| `stdlib/legal.tl` | Extended | AI Act type stubs (AiInferenceLog, ModelProvenance, HumanApproval) |

### Supporting (Already in Cargo.toml)

| Library | Purpose | Already Available |
|---------|---------|-------------------|
| `serde_json` | Audit report JSON output | Yes |
| `blake3` | Cryptographic attestation for model provenance | Yes |
| `sha2` | Alternative hash for provenance chains | Yes |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Evolving `ai_act_pass.rs` | New `ai_system_pass.rs` | Extra module; existing pass already owns E14xx range and AiActPass name |
| BLAKE3 attestation | Ed25519 signatures | BLAKE3 is simpler for content attestation; Ed25519 is for identity-bound signatures (different purpose) |
| Interpreter sentinels for logging | Compiler-emitted logging calls | Sentinels are consistent with all Phase 25-30 types; compiler emission is Phase 2+ complexity |

**Installation:** No new `cargo add` commands needed.

## Architecture Patterns

### Recommended Modified Files Structure
```
src/
  ai_act_pass.rs      # Extended: @ai_system, @explainable, @requires_human_approval
  interp.rs           # Extended: AiInferenceLog, ModelProvenance, HumanApproval sentinels
  main.rs             # Extended: --ai-act audit flag + report generator
stdlib/
  legal.tl            # Extended: AI Act type stubs
```

### Pattern 1: @ai_system Annotation (Compiler Pass Evolution)

**What:** Evolve the existing `@ai_risk_level(.high)` into a richer `@ai_system(risk: .high, art9: true, ...)` that captures EU AI Act obligations holistically.
**When to use:** Any AI system that must comply with EU AI Act.
**Follows:** Existing `AiActPass` pattern, but with backward compatibility for `@ai_risk_level`.

```nx
// Full @ai_system annotation
@ai_system(
    risk: .high,                    // prohibited | high | limited | minimal
    art9: true,                     // risk management system required
    purpose: "credit scoring",      // intended purpose (Art.13)
    deployer_info: true,            // instructions for deployers

    // Art.9 risk management sub-fields (required when art9: true)
    risk_assessment: true,          // risk identification and analysis done
    mitigation_measures: true,      // risk mitigation measures in place
    testing_metrics: true,          // testing with defined metrics performed
    residual_risk: true,            // residual risk deemed acceptable
)
fn credit_score(income: f64, history: i32) -> f64 {
    income * 0.5
}

// Backward compat: @ai_risk_level still works (alias)
@ai_risk_level(.high, human_oversight: true, risk_assessment: true, data_governance: true, transparency: true)
fn legacy_classifier(data: []f64) -> f64 { 0.0 }
```

Implementation: Extend `AiActPass` in `src/ai_act_pass.rs`:
```rust
// Recognize both annotation names
let ai_anns: Vec<&Annotation> = f.annotations.iter()
    .filter(|a| a.name == "ai_system" || a.name == "ai_risk_level")
    .collect();

// For @ai_system, validate art9 sub-fields when art9: true and risk: .high
if ann.name == "ai_system" {
    if has_field_true(ann, "art9") && is_high_risk(ann) {
        for required in &["risk_assessment", "mitigation_measures", "testing_metrics", "residual_risk"] {
            if !has_field_true(ann, required) {
                self.diags.error("E1403", format!("Art.9 risk management requires '{}' declaration", required), ann.span);
            }
        }
    }
}
```

Error codes (extending E14xx range):
- E1400: Unknown risk level (existing)
- E1401: Prohibited risk level (existing)
- E1402: High risk missing required fields (existing, for @ai_risk_level compat)
- **E1403**: Art.9 risk management missing required sub-fields (NEW)
- **E1404**: @explainable function missing explanation output (NEW)
- **E1405**: @requires_human_approval function missing HumanApproval.request() call (NEW)
- **E1406**: @ai_system on non-function item (NEW)
- W1400: Limited without transparency (existing)
- W1401: AI keyword function without classification (existing)
- **W1402**: @ai_system without art9: true on high-risk system (NEW)

### Pattern 2: Art.12 Inference Logging (Interpreter Sentinel)

**What:** `AiInferenceLog` type for recording AI system inputs/outputs per Art.12 record-keeping requirements.
**When to use:** Any high-risk AI system function that produces decisions/predictions.
**Follows:** `DoraCitIncident` sentinel pattern in interp.rs.

```nx
// Log an inference event
let log = AiInferenceLog.create("credit-scoring-v2")
let log = AiInferenceLog.log_inference(log, input_data, output_score)
let log = AiInferenceLog.log_inference(log, input_data2, output_score2)

// Verify tamper-evidence (Merkle chain)
let valid = AiInferenceLog.verify(log)

// Export for regulatory audit
let json = AiInferenceLog.export(log)
```

Implementation in interp.rs:
```rust
// Sentinel: "AiInferenceLog" -> Ok(Value::String("__module_AiInferenceLog__"))
// "AiInferenceLog.create" -> creates struct with system_id, entries: [], hash_chain
// "AiInferenceLog.log_inference" -> appends {input, output, timestamp, hash} to entries
// "AiInferenceLog.verify" -> recomputes hash chain, returns bool
// "AiInferenceLog.export" -> JSON serialization of all entries
```

AiInferenceLog struct fields:
- `system_id: String` -- AI system identifier
- `entries: []InferenceEntry` -- logged inferences
- `hash_chain: String` -- BLAKE3 chain hash for tamper evidence
- `created_at: String` -- ISO 8601 creation time

InferenceEntry fields:
- `timestamp: String` -- ISO 8601
- `input_hash: String` -- BLAKE3 hash of input (privacy: don't store raw input by default)
- `output: String` -- stringified output
- `entry_hash: String` -- BLAKE3(prev_hash + timestamp + input_hash + output)

### Pattern 3: @explainable Annotation (Art.13 Transparency)

**What:** Functions annotated `@explainable` must produce decision explanations alongside their outputs.
**When to use:** High-risk AI systems that must provide Art.13 transparency to deployers.

```nx
@ai_system(risk: .high, art9: true, risk_assessment: true, mitigation_measures: true, testing_metrics: true, residual_risk: true)
@explainable
fn credit_decision(income: f64, history: i32) -> CreditResult {
    let score = income * 0.5 + history * 10.0
    CreditResult {
        approved: score > 500.0,
        score: score,
        explanation: "Score {score}: income weight 50%, history weight {history * 10}"
        // ^^^ @explainable requires an 'explanation' field in return type
    }
}
```

Validation in `ai_act_pass.rs`:
```rust
// Check: function return type should contain 'explanation' field
// OR function body calls an explanation-generation function
fn validate_explainable(&mut self, f: &FnDecl) {
    let has_explanation = self.return_type_has_explanation_field(f)
        || self.body_calls_explain_function(f);
    if !has_explanation {
        self.diags.error("E1404",
            format!("@explainable function '{}' must produce an explanation (return struct with 'explanation' field or call explain())", f.name),
            f.span);
    }
}
```

Implementation approach: Pattern-match on the function body AST:
1. Check if any return expression is a struct literal containing a field named `explanation`
2. OR check if any expression in the body calls a function with "explain" in its name
3. This is a heuristic check (not full type system integration) -- consistent with how existing passes work

### Pattern 4: @requires_human_approval Gate (Art.14)

**What:** Functions annotated `@requires_human_approval` cannot autonomously produce final decisions -- they must include a human approval gate.
**When to use:** High-risk decisions that Art.14 mandates human oversight for.

```nx
@requires_human_approval
fn deny_loan(applicant_id: String, reason: String) -> LoanDecision {
    let approval = HumanApproval.request(
        decision: "deny_loan",
        subject: applicant_id,
        reason: reason
    )
    if approval.approved {
        LoanDecision { denied: true, reviewed_by: approval.reviewer }
    } else {
        LoanDecision { denied: false, reviewed_by: approval.reviewer }
    }
}
```

Validation in `ai_act_pass.rs`:
```rust
fn validate_human_approval(&mut self, f: &FnDecl) {
    let calls_approval = self.body_calls_human_approval(f);
    if !calls_approval {
        self.diags.error("E1405",
            format!("@requires_human_approval on '{}' but no HumanApproval.request() call found -- Art.14 requires human oversight gate", f.name),
            f.span);
    }
}

fn body_calls_human_approval(&self, f: &FnDecl) -> bool {
    // Walk function body looking for call to "HumanApproval.request"
    // or method call on HumanApproval sentinel
    walk_body_for_call(&f.body, "HumanApproval")
}
```

`HumanApproval` interpreter sentinel:
```rust
// "HumanApproval" -> Ok(Value::String("__module_HumanApproval__"))
// "HumanApproval.request" -> creates HumanApproval struct (simulated: auto-approves in interpreter)
// Fields: decision, subject, reason, approved (bool), reviewer (String), timestamp
```

In production, `HumanApproval.request()` would block until a human reviewer approves/denies via an external system. In the interpreter, it simulates approval with a log message, which is sufficient for compile-time validation.

### Pattern 5: Model Provenance (Annex IV Documentation)

**What:** Cryptographic chain linking training data to model to deployment per Annex IV.
**Follows:** `DoraCitIncident` immutable-update sentinel pattern.

```nx
// Create provenance record
let prov = ModelProvenance.create("credit-scorer-v2")
let prov = ModelProvenance.set_field(prov, "training_data", "dataset-2026q1-sha256:abc123")
let prov = ModelProvenance.set_field(prov, "pipeline", "xgboost-3.1.0")
let prov = ModelProvenance.set_field(prov, "metrics", "auc=0.94,f1=0.91")
let prov = ModelProvenance.set_field(prov, "deployer", "acme-bank")

// Attest (BLAKE3 of all fields)
let prov = ModelProvenance.attest(prov)

// Verify attestation
let valid = ModelProvenance.verify(prov)

// Export for Annex IV documentation
let doc = ModelProvenance.export(prov)
```

ModelProvenance struct fields:
- `model_id: String` -- unique model identifier
- `training_data: String` -- training data reference/hash
- `pipeline: String` -- training pipeline description
- `metrics: String` -- performance metrics
- `deployer: String` -- deploying entity
- `created_at: String` -- ISO 8601
- `attestation: String` -- BLAKE3 hash of all fields (empty until attest())
- `attested_at: String` -- ISO 8601 timestamp of attestation

### Pattern 6: tallow audit --ai-act Report

**What:** Extend the audit command with `--ai-act` flag for EU AI Act compliance report.
**Follows:** `run_dora_audit()` pattern in `main.rs`.

```rust
// In Command::Audit struct:
#[arg(long)]
ai_act: bool,      // NEW: EU AI Act compliance report

// In match:
if *ai_act {
    run_ai_act_audit(&program, &filename, format, errors, warnings, file);
}
```

Report covers:
1. AI system inventory (functions with `@ai_system` or `@ai_risk_level`)
2. Risk classification distribution (prohibited/high/limited/minimal)
3. Art.9 risk management compliance per system
4. Art.12 record-keeping status (AiInferenceLog usage detection)
5. Art.13 transparency status (@explainable annotation presence)
6. Art.14 human oversight status (@requires_human_approval presence)
7. Model provenance status (ModelProvenance usage detection)

### Anti-Patterns to Avoid

- **Breaking @ai_risk_level backward compat:** The existing pass has tests. `@ai_risk_level` MUST continue working as an alias. Do NOT rename it or remove support.
- **Full type-system integration for @explainable:** Don't try to verify the return type through the type checker. Use AST-level pattern matching (struct literal with "explanation" field name). The type checker doesn't track struct field names through the full program.
- **Blocking HumanApproval in interpreter:** The interpreter should simulate approval (auto-approve with log). Do NOT block on stdin or external input -- that breaks tests and scripted execution.
- **Storing raw inference inputs in AiInferenceLog:** Store BLAKE3 hashes of inputs, not raw data. Raw inputs may contain PII (private types). Hashing preserves audit trail without privacy leakage.
- **Making @explainable/@ requires_human_approval errors on ALL functions:** Only validate when the annotation is actually present. No heuristic warnings about missing annotations on AI-looking functions (W1401 already handles that for @ai_risk_level).

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Tamper-evident logging | Custom hash chain | BLAKE3 chain (same pattern as Phase 24 Merkle audit) | Proven pattern, BLAKE3 already in deps |
| JSON report output | Custom formatter | `serde_json::json!()` macro | Standard pattern across all audit reports |
| Timestamp generation | Custom date formatting | Existing `chrono_stub()` in main.rs | Consistent with CRA/NIS2/DORA reports |
| AST walking for call detection | Custom visitor | Pattern matching on `ExprKind::Call` / `ExprKind::MethodCall` / `ExprKind::FieldAccess` | Consistent with how other passes detect function calls |
| UUID generation | Custom random ID | `format!("ai-{:016x}", rand::random::<u64>())` | Same pattern as DoraCitIncident |

**Key insight:** Phase 31 adds three new annotation names to the existing `ai_act_pass.rs` and three new interpreter sentinel types. The heavy lifting (annotation parsing, error code infrastructure, audit report framework) is already done.

## Common Pitfalls

### Pitfall 1: E14xx Error Code Collision
**What goes wrong:** New error codes collide with existing E1400-E1402, W1400-W1401.
**Why it happens:** The existing AI Act pass already uses 5 codes in the E14xx range.
**How to avoid:** New codes start at E1403. Current allocation: E1400 (unknown risk), E1401 (prohibited), E1402 (high missing fields), W1400 (limited no transparency), W1401 (AI keyword no classification). Use E1403-E1406 and W1402 for new features.
**Warning signs:** Test failures on existing ai_act_pass tests.

### Pitfall 2: @ai_risk_level Backward Compatibility
**What goes wrong:** Evolving the annotation breaks the 7 existing tests in `ai_act_pass.rs`.
**Why it happens:** Renaming the annotation or changing field validation for the old name.
**How to avoid:** Support BOTH names. `@ai_risk_level` continues to work exactly as before. `@ai_system` is the new recommended name with additional Art.9 fields. The pass checks `a.name == "ai_system" || a.name == "ai_risk_level"`.
**Warning signs:** Any of the 7 existing tests failing.

### Pitfall 3: AST Pattern Matching Depth for @explainable
**What goes wrong:** The check for "explanation" field in return structs misses nested patterns.
**Why it happens:** Struct literals can be nested, and the return expression may be complex.
**How to avoid:** Walk the function body recursively looking for ANY struct literal containing a field named "explanation", or ANY call to a function containing "explain" in its name. Don't try to be precise about return position -- heuristic is fine.
**Warning signs:** False negatives (functions with explanation fields not detected) or false positives.

### Pitfall 4: HumanApproval Sentinel Registration
**What goes wrong:** HumanApproval module sentinel not recognized in identifier resolution.
**Why it happens:** New sentinels need to be added in the identifier resolution match in interp.rs (~line 1280+).
**How to avoid:** Add three entries: `"AiInferenceLog"`, `"ModelProvenance"`, `"HumanApproval"` in the identifier match block alongside existing sentinels like `"DoraCitIncident"`.
**Warning signs:** RuntimeError: unknown identifier 'AiInferenceLog'.

### Pitfall 5: Merkle Hash Chain Ordering
**What goes wrong:** Hash chain verification fails because entries are not deterministically ordered.
**Why it happens:** If entries can be appended concurrently or out of order.
**How to avoid:** AiInferenceLog.log_inference always appends to the end. Each entry's hash = BLAKE3(previous_hash || timestamp || input_hash || output). First entry uses "genesis" as previous_hash.
**Warning signs:** AiInferenceLog.verify() returning false on valid logs.

## Code Examples

### @ai_system Annotation with Art.9 Compliance
```nx
// Full Art.9 compliant high-risk AI system
@ai_system(
    risk: .high,
    art9: true,
    purpose: "automated credit scoring",
    risk_assessment: true,
    mitigation_measures: true,
    testing_metrics: true,
    residual_risk: true
)
@explainable
@requires_human_approval
fn credit_decision(income: f64, debt: f64, history: i32) -> CreditResult {
    let score = income * 0.4 - debt * 0.3 + history * 15.0
    let approved = score > 600.0

    let approval = HumanApproval.request(
        decision: "credit_decision",
        subject: "applicant",
        reason: "score={score}, threshold=600"
    )

    CreditResult {
        approved: approval.approved,
        score: score,
        explanation: "Credit score {score}: income contributes {income * 0.4}, debt reduces by {debt * 0.3}, history adds {history * 15.0}",
        reviewed_by: approval.reviewer
    }
}
```

### Art.12 Inference Logging
```nx
// Create and use inference log
let log = AiInferenceLog.create("fraud-detector-v3")
let log = AiInferenceLog.log_inference(log, "tx-12345-features", "fraud_score=0.87")
let log = AiInferenceLog.log_inference(log, "tx-12346-features", "fraud_score=0.12")

// Verify log integrity
let valid = AiInferenceLog.verify(log)
print("Log tamper-free: {valid}")

// Export for Art.12 audit
let report = AiInferenceLog.export(log)
```

### Model Provenance (Annex IV)
```nx
let prov = ModelProvenance.create("fraud-detector-v3")
let prov = ModelProvenance.set_field(prov, "training_data", "transactions-2024-2025-blake3:a1b2c3")
let prov = ModelProvenance.set_field(prov, "pipeline", "pytorch-2.3 + custom-features-v4")
let prov = ModelProvenance.set_field(prov, "metrics", "precision=0.96,recall=0.91,auc=0.97")
let prov = ModelProvenance.set_field(prov, "deployer", "bank-eu-operations")

let prov = ModelProvenance.attest(prov)
let valid = ModelProvenance.verify(prov)
let doc = ModelProvenance.export(prov)
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| No AI regulation | EU AI Act (Regulation 2024/1689) | Published Aug 2024, enters force Aug 2025-2027 staged | All high-risk AI systems in EU need compliance |
| Basic risk classification only | Full Art.9/12/13/14 enforcement | Phase 31 (extends Phase 25 @ai_risk_level) | Compile-time AI Act compliance |
| Post-hoc model documentation | Provenance-at-creation with attestation | Annex IV technical documentation | Training data -> model -> deployment chain |
| No transparency obligation | @explainable with mandatory explanation output | Art.13 transparency requirement | Deployers must understand AI decisions |
| Full automation allowed | @requires_human_approval gate | Art.14 human oversight | High-risk decisions need human review |

**EU AI Act timeline:**
- **Aug 1, 2024**: Published in Official Journal (Regulation 2024/1689)
- **Feb 2, 2025**: Prohibited AI practices apply
- **Aug 2, 2025**: General-purpose AI model obligations + governance provisions apply
- **Aug 2, 2026**: Most obligations for high-risk AI systems apply (including Art.6, 9, 12, 13, 14)
- **Aug 2, 2027**: Full application including Annex I product-related AI systems

## Open Questions

1. **@explainable enforcement granularity**
   - What we know: Art.13 requires "sufficient transparency to enable deployers to interpret outputs." This is vague.
   - What's unclear: Should @explainable check for a specific explanation format, or just presence of an "explanation" field?
   - Recommendation: Check for field name "explanation" in returned struct OR call to explain/explanation function. Don't enforce format -- that's domain-specific.

2. **HumanApproval.request() runtime behavior**
   - What we know: Art.14 requires human oversight capability. In production, this should block until a human approves.
   - What's unclear: How should the interpreter handle this in automated test runs?
   - Recommendation: Interpreter auto-approves with a simulated reviewer name and log message. Codegen can later integrate with external approval systems (webhooks, queues). Phase 31 focuses on compile-time enforcement that the gate EXISTS, not runtime blocking.

3. **AiInferenceLog storage of raw inputs**
   - What we know: Art.12 requires recording inputs/outputs. But inputs may be private types (PII).
   - What's unclear: Should logs store raw values or hashes?
   - Recommendation: Store BLAKE3 hashes of inputs by default (privacy-safe). Provide `log_inference_raw()` variant for non-PII inputs. This aligns with Tallow's privacy-by-default philosophy.

4. **@ai_system vs @ai_risk_level naming**
   - What we know: Phase 25 introduced `@ai_risk_level`. Phase 31 adds richer semantics.
   - What's unclear: Should we deprecate `@ai_risk_level`?
   - Recommendation: Support both. `@ai_risk_level` is a valid subset. Emit W1402 when `@ai_risk_level(.high)` is used without Art.9 fields, suggesting migration to `@ai_system`. No hard deprecation.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust `#[test]` + cargo test |
| Config file | `Cargo.toml` |
| Quick run command | `cargo test --lib -- ai_act_pass ai_inference model_provenance human_approval` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test` |

### Phase Requirements -> Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| AIAC-01 | @ai_system annotation with risk + art9 validated | unit | `cargo test --lib ai_act_pass -- ai_system` | Partial (ai_act_pass.rs tests exist for @ai_risk_level) |
| AIAC-02 | Art.9 sub-fields validated when art9: true and risk: .high | unit | `cargo test --lib ai_act_pass -- art9` | No -- Wave 0 |
| AIAC-03 | AiInferenceLog creates, logs, verifies, exports | unit | `cargo test --lib -- ai_inference_log` | No -- Wave 0 |
| AIAC-04 | @explainable requires explanation output | unit | `cargo test --lib ai_act_pass -- explainable` | No -- Wave 0 |
| AIAC-05 | @requires_human_approval requires HumanApproval call | unit | `cargo test --lib ai_act_pass -- human_approval` | No -- Wave 0 |
| AIAC-06 | HumanApproval override/stop capability | unit | `cargo test --lib -- human_approval_override` | No -- Wave 0 |
| AIAC-07 | ModelProvenance create/attest/verify chain | unit | `cargo test --lib -- model_provenance` | No -- Wave 0 |
| AIAC-08 | tallow audit --ai-act report generation | integration | `cargo test --lib -- ai_act_audit` | No -- Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test --lib -- ai_act_pass ai_inference model_provenance human_approval`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] `src/ai_act_pass.rs` -- extend with @ai_system, @explainable, @requires_human_approval validation + tests
- [ ] `src/interp.rs` -- AiInferenceLog, ModelProvenance, HumanApproval sentinels + tests
- [ ] `src/main.rs` -- `--ai-act` audit flag + report generation
- [ ] `stdlib/legal.tl` -- AI Act type stubs (AiInferenceLog, ModelProvenance, HumanApproval)

*(Existing test infrastructure covers framework needs -- no new test config required)*

## Sources

### Primary (HIGH confidence)
- Existing `src/ai_act_pass.rs` -- 192 lines, 7 tests, E14xx error codes, @ai_risk_level validation (Phase 25)
- Existing `src/interp.rs` -- DoraCitIncident sentinel pattern (~lines 1297, 3347-3441), proven immutable-update struct pattern
- Existing `src/main.rs` -- audit infrastructure (run_dora_audit pattern, Command::Audit struct with --cra/--nis2/--dora flags)
- Existing `src/agent_pass.rs` -- @agent_task annotation parsing pattern for multi-field annotations
- EU AI Act Regulation 2024/1689 -- [Article 9: Risk Management System](https://www.euaiact.com/article/9), [Article 12: Record-Keeping](https://www.euaiact.com/article/12), [Article 13: Transparency](https://www.euaiact.com/article/13), [Article 14: Human Oversight](https://www.euaiact.com/article/14)
- EU AI Act [Annex IV: Technical Documentation](https://www.euaiact.com/annex/4) -- training data provenance, performance metrics, deployer documentation

### Secondary (MEDIUM confidence)
- [Article 11: Technical Documentation](https://www.euaiact.com/article/11) -- references Annex IV, requires pre-market documentation with SME simplification
- [Article 6: Classification Rules](https://www.euaiact.com/article/6) and [Annex III: High-Risk Categories](https://artificialintelligenceact.eu/annex/3/) -- biometrics, critical infrastructure, education, employment, etc.
- [EU AI Act High-Level Summary](https://artificialintelligenceact.eu/high-level-summary/) -- timeline and scope overview

### Tertiary (LOW confidence)
- Exact enforcement practices for Art.13 "sufficient transparency" -- varies by domain and notified body interpretation. Our heuristic approach (check for explanation field) is pragmatic but may need refinement based on enforcement guidance expected Q4 2026.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- zero new dependencies, all patterns proven in Phases 25-30
- Architecture: HIGH -- follows established annotation pass pattern (ai_act_pass.rs) and interpreter sentinel pattern (DoraCitIncident)
- EU AI Act articles: HIGH -- Articles 9, 12, 13, 14 are well-defined in published regulation; Annex IV training data requirements are specific
- @explainable enforcement: MEDIUM -- Art.13 "sufficient transparency" is deliberately vague; our heuristic may need iteration
- Human oversight runtime: MEDIUM -- compile-time gate verification is solid; runtime blocking behavior is deferred
- Pitfalls: HIGH -- error code allocation is mapped, backward compat strategy is clear

**Research date:** 2026-03-17
**Valid until:** 2026-04-17 (regulation is published and stable; enforcement guidance may evolve)
