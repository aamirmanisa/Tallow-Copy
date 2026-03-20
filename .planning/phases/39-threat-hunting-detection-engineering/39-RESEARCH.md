# Phase 39: Threat Hunting & Detection Engineering - Research

**Researched:** 2026-03-17
**Domain:** YARA-X integration, Sigma rule type system, detection annotations, detection-as-code CI/CD, ATT&CK coverage auditing
**Confidence:** HIGH

## Summary

Phase 39 builds on Phase 38's STIX 2.1 types and MITRE ATT&CK taxonomy to deliver a complete detection engineering toolkit within Tallow. The core deliverables are: (1) YARA-X rule compilation and scanning as language primitives, (2) Sigma rule type system with multi-target SIEM emission, (3) a `@detection` compiler annotation mapping rules to ATT&CK techniques, (4) detection-as-code CI/CD validation, and (5) `tallow audit --detection-coverage` for ATT&CK gap analysis.

The established Tallow patterns for this are well-proven: module sentinels in `interp.rs` for type dispatch (like `DoraCitIncident`, `MpcSession`, `IntelGraph`), annotation-based compiler passes (like `opsec_pass.rs`, `cra_pass.rs`, `nis2_pass.rs`), and `tallow audit --flag` CLI extensions (like `--cra`, `--nis2`, `--dora`). Phase 39 follows these patterns exactly.

**Primary recommendation:** Simulate YARA-X and Sigma at the type system level (struct-based rule representation with method dispatch) rather than pulling in the full `yara-x` crate (~42K SLOC) or Sigma parsing crates. This matches the project's established pattern of simulating complex external systems while maintaining correct API shapes (like WireGuard, Tor, HSM, HACL* in prior phases). The `@detection` pass follows the two-phase collect-then-validate pattern used by `OpsecPass`, `CraPass`, and `Nis2Pass`.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| THUNT-01 | `HuntHypothesis.define(description, techniques, data_sources)` -- structured hypothesis with testable conditions and required data sources | Module sentinel `__module_HuntHypothesis__` + immutable-update struct pattern (like DoraCitIncident) |
| THUNT-02 | `LogQuery.search(source, filter, timerange)` -- unified log search across heterogeneous sources with normalized output | Struct with `.search()` method dispatch returning normalized Value::Array results |
| THUNT-03 | `AnomalyDetector.baseline(data)` / `.detect(new_data)` -- statistical anomaly detection using z-score/IQR methods | Simulated statistical methods on struct fields; z-score = (x - mean) / stddev, IQR = Q3 - Q1 |
| THUNT-04 | `BehaviorChain.detect(events, pattern)` -- multi-event behavior chain detection with temporal ordering constraints | Pattern matching on event arrays with timestamp ordering validation |
| THUNT-05 | `ThreatModel.stride(system)` / `.attack_tree(goal)` -- STRIDE threat modeling and attack tree generation | Struct methods generating typed threat model reports as Value::Array of findings |
| THUNT-06 | `HuntNotebook.create(hypothesis)` -- interactive hunt notebook with embedded queries, visualizations, and evidence linking | Struct wrapping hypothesis with sections array; `.add_query()` / `.add_evidence()` / `.export()` methods |
</phase_requirements>

**Additionally from ROADMAP success criteria (implicit requirements):**

| ID | Description | Research Support |
|----|-------------|-----------------|
| SC-1 | `YaraRule.compile(source).scan(target)` integrates YARA-X | Module sentinel + compile/scan method dispatch; simulated matching engine |
| SC-2 | `SigmaRule` type with multi-target emission (Splunk/Elastic/Sentinel) | Sigma YAML parsing via serde_yaml + backend string emitters |
| SC-3 | `@detection` annotation maps rules to ATT&CK techniques | DetectionPass compiler pass with E19xx error codes |
| SC-4 | Detection-as-code CI/CD validates rule quality | `tallow detection validate` or equivalent subcommand |
| SC-5 | `tallow audit --detection-coverage` reports ATT&CK gaps | CLI extension following --cra/--nis2/--dora pattern |

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| serde_yaml | 0.9 | Sigma rule YAML parsing | Standard Rust YAML parser; Sigma rules are YAML |
| serde + serde_json | 1.x (existing) | Rule serialization and STIX export | Already in Cargo.toml |
| blake3 | 1.8 (existing) | Rule content hashing for deduplication | Already in Cargo.toml |
| chrono | 0.4 (existing) | Timestamps for rule metadata and hunt notebooks | Already in Cargo.toml |
| uuid | 1.x (existing) | STIX-compliant IDs for detection objects | Already in Cargo.toml |

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| yara-x | NOT ADDED | Real YARA-X scanning engine | Deferred -- simulated API shape now, real crate integration in future phase |
| sigma-rust | NOT ADDED | Real Sigma rule evaluation | Deferred -- simulated evaluation with correct struct shapes |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| serde_yaml for Sigma parsing | Manual YAML parser | serde_yaml is standard, well-tested, adds ~50KB to binary |
| Simulated YARA matching | Real yara-x crate (42K SLOC) | yara-x adds massive dep tree; simulation maintains API shape for future drop-in replacement |
| Simulated Sigma evaluation | sigmars or sigma-rust crate | Both are immature (<1.0); simulation gives correct API, real eval deferred |

**Installation (new dependency only):**
```toml
serde_yaml = "0.9"
```

## Architecture Patterns

### Recommended Project Structure

```
src/
├── stdlib/
│   └── detection.rs          # YaraRule, SigmaRule, HuntHypothesis, LogQuery,
│                              # AnomalyDetector, BehaviorChain, ThreatModel,
│                              # HuntNotebook, DetectionCoverage dispatch
├── detection_pass.rs          # @detection annotation compiler pass (E19xx)
├── interp.rs                  # Module sentinels + call_function dispatch
├── main.rs                    # tallow audit --detection-coverage CLI
└── ast.rs                     # (no changes expected -- @detection uses existing annotation syntax)
```

### Pattern 1: Module Sentinel Registration

**What:** Each new top-level type gets a `__module_TypeName__` sentinel in `interp.rs` identifier resolution, and a `TypeName.method` entry in `call_function`.
**When to use:** For every new type: YaraRule, SigmaRule, HuntHypothesis, LogQuery, AnomalyDetector, BehaviorChain, ThreatModel, HuntNotebook.
**Example:**
```rust
// In interp.rs identifier resolution (around line 1297):
"YaraRule" => Ok(Value::String("__module_YaraRule__".to_string())),
"SigmaRule" => Ok(Value::String("__module_SigmaRule__".to_string())),
"HuntHypothesis" => Ok(Value::String("__module_HuntHypothesis__".to_string())),
"LogQuery" => Ok(Value::String("__module_LogQuery__".to_string())),
"AnomalyDetector" => Ok(Value::String("__module_AnomalyDetector__".to_string())),
"BehaviorChain" => Ok(Value::String("__module_BehaviorChain__".to_string())),
"ThreatModel" => Ok(Value::String("__module_ThreatModel__".to_string())),
"HuntNotebook" => Ok(Value::String("__module_HuntNotebook__".to_string())),

// In call_function dispatch:
"YaraRule.compile" => { /* dispatch to stdlib::detection::yara_compile */ }
"SigmaRule.parse" => { /* dispatch to stdlib::detection::sigma_parse */ }
```

### Pattern 2: Immutable-Update Struct Methods

**What:** Methods on Value::Struct return new structs with updated fields (never mutate in place).
**When to use:** For all stateful types (HuntNotebook, HuntHypothesis, AnomalyDetector with baseline).
**Example:**
```rust
// Pattern from DoraCitIncident, MpcSession:
fn hunt_notebook_add_query(object: &Value, args: Vec<Value>) -> StdlibResult {
    let Value::Struct { name, fields } = object else {
        return Err("add_query: expected HuntNotebook".into());
    };
    let mut new_fields = fields.clone();
    // Find "sections" array, append new query section
    // Return Ok(Value::Struct { name, fields: new_fields })
}
```

### Pattern 3: Two-Phase Annotation Pass

**What:** `DetectionPass` collects all `@detection` annotations in Phase 1, then validates ATT&CK technique references and rule bindings in Phase 2.
**When to use:** For `@detection` compiler pass.
**Example:**
```rust
// Follows OpsecPass, CraPass pattern:
pub struct DetectionPass<'a> {
    program: &'a Program,
    pub diags: Diagnostics,
}

impl<'a> DetectionPass<'a> {
    pub fn check(mut self) -> Diagnostics {
        // Phase 1: Collect @detection annotations
        for item in &self.program.items {
            if let Item::FnDecl(f) = item {
                self.check_fn(f);
            }
        }
        self.diags
    }
}
```

### Pattern 4: Audit CLI Extension

**What:** `tallow audit --detection-coverage` added alongside `--cra`, `--nis2`, `--dora` in main.rs audit command.
**When to use:** For the detection coverage gap report.
**Example:**
```rust
// In main.rs audit match arm:
if args.contains(&"--detection-coverage".to_string()) {
    run_detection_coverage_audit(&filename, json_output);
    return;
}
```

### Anti-Patterns to Avoid

- **Pulling in full yara-x crate:** Adds ~42K SLOC and heavy dep tree. Simulate the API shape instead, as done with WireGuard, Tor, HSM, HACL* in prior phases.
- **Real Sigma evaluation engine:** No mature Rust crate exists. Simulate evaluation; real engine deferred.
- **Mutable struct methods:** All Tallow types use immutable-update pattern. Never modify Value::Struct in place.
- **Hardcoded ATT&CK technique list:** Use a static lookup table with technique ID validation (Txxxx / Txxxx.xxx format) rather than embedding the full MITRE matrix.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| YAML parsing | Custom Sigma YAML parser | serde_yaml 0.9 | Sigma is YAML; serde_yaml handles all edge cases |
| UUID generation | Custom ID scheme | uuid crate (existing) | STIX 2.1 requires UUIDv4 format IDs |
| Hashing for rule dedup | Custom hash | blake3 (existing) | Already used everywhere in the project |
| Timestamp handling | String manipulation | chrono (existing) | ISO 8601 timestamps for audit logs |
| STIX export | Custom JSON builder | serde_json (existing) | Consistent with Phase 22 IntelGraph.export_stix pattern |

**Key insight:** Almost all dependencies are already in Cargo.toml. The only new dependency is `serde_yaml` for Sigma rule parsing.

## Common Pitfalls

### Pitfall 1: ATT&CK Technique ID Validation
**What goes wrong:** Accepting invalid technique IDs (e.g., "T99999", "TA0001" confused with technique vs tactic)
**Why it happens:** ATT&CK uses different ID schemas: tactics (TAxxxx), techniques (Txxxx), sub-techniques (Txxxx.xxx)
**How to avoid:** Validate format `T\d{4}(\.\d{3})?` at compile time in the `@detection` pass. Store a static table of known technique IDs for HIGH confidence validation, but also accept unknown IDs with a warning (ATT&CK updates quarterly).
**Warning signs:** Tests passing technique IDs that start with "TA" (those are tactics, not techniques)

### Pitfall 2: Sigma Backend Emission Differences
**What goes wrong:** Generating identical query syntax for all SIEM targets
**Why it happens:** Each SIEM has different query syntax (Splunk SPL, Elastic KQL/Lucene, Sentinel KQL)
**How to avoid:** Each backend emitter is a separate function that maps Sigma detection fields to target-specific syntax. Start with simple field:value mapping, not full condition evaluation.
**Warning signs:** All backends producing identical output strings

### Pitfall 3: YARA Rule String Escaping
**What goes wrong:** YARA rule source strings containing backslashes, hex patterns, or regex are mangled
**Why it happens:** Tallow string interpolation or escaping interferes with YARA syntax
**How to avoid:** Treat YARA source as raw string (no interpolation). The `YaraRule.compile(source)` method takes the source verbatim.
**Warning signs:** YARA rules with `\x` hex patterns or `/regex/` failing to compile

### Pitfall 4: Anomaly Detection Statistical Edge Cases
**What goes wrong:** Division by zero in z-score when baseline has zero standard deviation
**Why it happens:** All baseline values identical (stddev = 0)
**How to avoid:** Guard stddev == 0 with explicit check; return 0.0 z-score or flag as "insufficient variance"
**Warning signs:** NaN or Infinity in anomaly scores

### Pitfall 5: Stack Overflow on Large Compiler Pass
**What goes wrong:** `detection_pass.rs` tests crash with stack overflow
**Why it happens:** Known issue -- large match/dispatch functions need RUST_MIN_STACK=8388608
**How to avoid:** Run tests with `RUST_MIN_STACK=8388608` (already standard in this project). Keep the detection pass AST walk iterative, not deeply recursive.
**Warning signs:** Segfault in test runs without the RUST_MIN_STACK env var

## Code Examples

### YaraRule.compile(source).scan(target)

```rust
// In stdlib/detection.rs
// Source: follows DoraCitIncident.new pattern from interp.rs

pub fn yara_compile(args: Vec<Value>) -> StdlibResult {
    let source = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("YaraRule.compile: expected source string".into()),
    };
    // Simulate compilation: hash the source as "compiled rules"
    let rule_hash = blake3::hash(source.as_bytes()).to_hex().to_string();
    Ok(Value::Struct {
        name: "YaraRule".to_string(),
        fields: vec![
            ("source".to_string(), Value::String(source)),
            ("compiled_hash".to_string(), Value::String(rule_hash)),
            ("is_compiled".to_string(), Value::Bool(true)),
        ],
    })
}

pub fn yara_scan(object: &Value, args: Vec<Value>) -> StdlibResult {
    let Value::Struct { fields, .. } = object else {
        return Err("scan: expected YaraRule struct".into());
    };
    let source = fields.iter()
        .find(|(k, _)| k == "source")
        .and_then(|(_, v)| if let Value::String(s) = v { Some(s) } else { None })
        .ok_or("scan: missing source field")?;
    let target = match args.first() {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bytes(b)) => String::from_utf8_lossy(b).to_string(),
        _ => return Err("scan: expected target string or bytes".into()),
    };
    // Simulated scan: check if any YARA string literal appears in target
    let matches = extract_yara_strings(source)
        .iter()
        .filter(|s| target.contains(s.as_str()))
        .map(|s| Value::Struct {
            name: "YaraMatch".to_string(),
            fields: vec![
                ("rule".to_string(), Value::String("matched_rule".into())),
                ("offset".to_string(), Value::Int(target.find(s.as_str()).unwrap_or(0) as i128)),
                ("length".to_string(), Value::Int(s.len() as i128)),
                ("data".to_string(), Value::String(s.clone())),
            ],
        })
        .collect::<Vec<_>>();
    Ok(Value::Struct {
        name: "ScanResult".to_string(),
        fields: vec![
            ("matched".to_string(), Value::Bool(!matches.is_empty())),
            ("matches".to_string(), Value::Array(matches)),
        ],
    })
}
```

### SigmaRule with Multi-Target Emission

```rust
// Sigma rule YAML structure (parsed via serde_yaml):
#[derive(serde::Deserialize)]
struct SigmaRuleYaml {
    title: String,
    id: Option<String>,
    status: Option<String>,
    description: Option<String>,
    logsource: SigmaLogsource,
    detection: serde_yaml::Value,  // flexible structure
    level: Option<String>,
    tags: Option<Vec<String>>,
}

#[derive(serde::Deserialize)]
struct SigmaLogsource {
    product: Option<String>,
    service: Option<String>,
    category: Option<String>,
}

// Backend emission:
fn emit_splunk(rule: &SigmaRuleYaml) -> String {
    // Convert detection fields to SPL: index=* field="value" | ...
    format!("index=* sourcetype={} {}",
        rule.logsource.service.as_deref().unwrap_or("*"),
        emit_splunk_detection(&rule.detection))
}

fn emit_elastic(rule: &SigmaRuleYaml) -> String {
    // Convert to Lucene/KQL: field:"value" AND ...
    emit_elastic_detection(&rule.detection)
}

fn emit_sentinel(rule: &SigmaRuleYaml) -> String {
    // Convert to KQL: TableName | where field == "value"
    format!("{} | where {}",
        sigma_logsource_to_sentinel_table(&rule.logsource),
        emit_sentinel_detection(&rule.detection))
}
```

### @detection Annotation Pass

```rust
// In detection_pass.rs
// Error codes: E19xx range
// E1900: @detection missing technique_id
// E1901: invalid ATT&CK technique ID format
// E1902: @detection missing rule_type
// E1903: @detection on non-function item
// W1900: unknown ATT&CK technique ID (not in static table)

pub struct DetectionPass<'a> {
    program: &'a Program,
    pub diags: Diagnostics,
    detections: Vec<DetectionInfo>,  // collected for coverage analysis
}

struct DetectionInfo {
    fn_name: String,
    technique_ids: Vec<String>,
    rule_type: String,  // "yara" | "sigma" | "custom"
    confidence: String, // "high" | "medium" | "low"
}

impl<'a> DetectionPass<'a> {
    pub fn check(mut self) -> (Diagnostics, Vec<DetectionInfo>) {
        for item in &self.program.items {
            if let Item::FnDecl(f) = item {
                self.check_fn(f);
            }
        }
        (self.diags, self.detections)
    }

    fn check_fn(&mut self, f: &FnDecl) {
        for ann in &f.annotations {
            if ann.name == "detection" {
                self.validate_detection_annotation(f, ann);
            }
        }
    }

    fn validate_detection_annotation(&mut self, f: &FnDecl, ann: &Annotation) {
        // Validate technique_id format: T\d{4}(\.\d{3})?
        // Validate rule_type is known
        // Collect for coverage analysis
    }
}
```

### Detection Coverage Audit

```rust
// In main.rs, following --cra/--nis2/--dora pattern:
fn run_detection_coverage_audit(filename: &str, json_output: bool) {
    let source = std::fs::read_to_string(filename).unwrap();
    let program = parse_program(&source);

    let pass = DetectionPass::new(&program);
    let (diags, detections) = pass.check();

    // Build coverage map: technique_id -> Vec<detection_fn>
    let mut coverage: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for det in &detections {
        for tid in &det.technique_ids {
            coverage.entry(tid.clone()).or_default().push(det.fn_name.clone());
        }
    }

    // Known ATT&CK techniques (static table of ~200 most common)
    let all_techniques = known_attack_techniques();
    let covered = coverage.len();
    let total = all_techniques.len();
    let gaps: Vec<_> = all_techniques.iter()
        .filter(|t| !coverage.contains_key(t.id))
        .collect();

    if json_output {
        // JSON report
    } else {
        println!("tallow audit --detection-coverage: {filename}");
        println!("ATT&CK Detection Coverage Report");
        println!("========================================");
        println!("  Techniques covered:  {covered}/{total} ({:.0}%)",
            covered as f64 / total as f64 * 100.0);
        println!("  Detection rules:     {}", detections.len());
        println!("  Coverage gaps:       {}", gaps.len());
        // List top gaps by tactic
    }
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| YARA (C library) | YARA-X (pure Rust rewrite) | 2024 | VirusTotal uses YARA-X in production; ~1.88.0 current version |
| Sigma v1 (no backends spec) | Sigma v2.2 with pySigma backends | 2023-2025 | Standard YAML format, 3000+ community rules |
| Manual ATT&CK mapping | Detection-as-code with automated mapping | 2024-2025 | CI/CD validates rule quality before deployment |
| Standalone YARA + Sigma tools | Integrated detection platforms | 2025 | Stellar Cyber, Datadog SIEM ATT&CK maps |

**Deprecated/outdated:**
- YARA (original C): Being replaced by YARA-X. The `yara` Rust crate wraps the C library; `yara-x` is pure Rust.
- Sigma v1 format: Superseded by Sigma v2.x with structured backends and processing pipelines.
- Manual threat hunting without hypothesis structure: Modern practice requires structured hypotheses, data source mapping, and evidence chains.

## Open Questions

1. **Should serde_yaml be a hard dependency or optional feature?**
   - What we know: serde_yaml 0.9 is lightweight (~15K SLOC) and well-maintained
   - What's unclear: Whether it increases compile times significantly
   - Recommendation: Add as default dependency -- Sigma parsing is core to the phase

2. **ATT&CK technique table size**
   - What we know: Full Enterprise ATT&CK has ~200 techniques, ~600 sub-techniques
   - What's unclear: How many to embed statically vs. accept any format-valid ID
   - Recommendation: Embed ~200 top-level technique IDs with names for coverage reporting. Accept any valid Txxxx.xxx format for annotations (with W1900 warning for unknown IDs).

3. **Phase 38 dependency**
   - What we know: Phase 38 (STIX/ATT&CK types) is listed as dependency but not yet implemented
   - What's unclear: Whether Phase 39 needs Phase 38's types or can be self-contained
   - Recommendation: Phase 39 can define its own ATT&CK technique validation and STIX integration (the IntelGraph/STIX infrastructure from Phase 22 already exists in `stdlib/osint.rs`). Phase 38's forensic artifact types are orthogonal.

## Validation Architecture

### Test Framework

| Property | Value |
|----------|-------|
| Framework | Rust built-in `#[test]` + `#[cfg(test)]` |
| Config file | None -- standard Cargo test |
| Quick run command | `RUST_MIN_STACK=8388608 cargo test detection --lib 2>&1 \| tail -20` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test --lib 2>&1 \| tail -5` |

### Phase Requirements -> Test Map

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| THUNT-01 | HuntHypothesis.define with techniques + data_sources | unit | `cargo test hunt_hypothesis --lib` | No -- Wave 0 |
| THUNT-02 | LogQuery.search returns normalized results | unit | `cargo test log_query --lib` | No -- Wave 0 |
| THUNT-03 | AnomalyDetector baseline + z-score/IQR detect | unit | `cargo test anomaly_detector --lib` | No -- Wave 0 |
| THUNT-04 | BehaviorChain.detect with temporal ordering | unit | `cargo test behavior_chain --lib` | No -- Wave 0 |
| THUNT-05 | ThreatModel.stride + attack_tree generation | unit | `cargo test threat_model --lib` | No -- Wave 0 |
| THUNT-06 | HuntNotebook.create + add_query + export | unit | `cargo test hunt_notebook --lib` | No -- Wave 0 |
| SC-1 | YaraRule.compile().scan() returns matches | unit | `cargo test yara_rule --lib` | No -- Wave 0 |
| SC-2 | SigmaRule multi-target emission (Splunk/Elastic/Sentinel) | unit | `cargo test sigma_rule --lib` | No -- Wave 0 |
| SC-3 | @detection pass validates technique IDs | unit | `cargo test detection_pass --lib` | No -- Wave 0 |
| SC-4 | Detection-as-code validation (rule quality checks) | unit | `cargo test detection_validate --lib` | No -- Wave 0 |
| SC-5 | tallow audit --detection-coverage gap report | unit | `cargo test detection_coverage --lib` | No -- Wave 0 |

### Sampling Rate
- **Per task commit:** `RUST_MIN_STACK=8388608 cargo test detection --lib 2>&1 | tail -20`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test --lib 2>&1 | tail -5`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] `src/stdlib/detection.rs` -- new module for all detection types (YaraRule, SigmaRule, HuntHypothesis, LogQuery, AnomalyDetector, BehaviorChain, ThreatModel, HuntNotebook)
- [ ] `src/detection_pass.rs` -- @detection annotation compiler pass
- [ ] `serde_yaml = "0.9"` in Cargo.toml -- for Sigma YAML parsing
- [ ] Module sentinels in interp.rs for 8 new types
- [ ] `stdlib/mod.rs` dispatch routing for detection module

## Sources

### Primary (HIGH confidence)
- [yara-x crate](https://crates.io/crates/yara-x) v1.88.0 -- pure Rust YARA rewrite by VirusTotal, production-proven
- [yara-x Rust API docs](https://docs.rs/yara-x/latest/yara_x/) -- Compiler/Scanner/Rules types and methods
- [Sigma rule specification](https://sigmahq.io/docs/basics/rules.html) -- YAML format, detection section, logsource, condition syntax
- [Sigma backends](https://sigmahq.io/docs/digging-deeper/backends) -- Splunk, Elastic, Sentinel conversion architecture
- [MITRE ATT&CK](https://attack.mitre.org/) -- technique taxonomy and coverage framework
- Existing Tallow codebase: `src/stdlib/osint.rs` (STIX export, IntelGraph), `src/opsec_pass.rs` (annotation pass pattern), `src/cra_pass.rs` (audit CLI pattern), `src/nis2_pass.rs` (crypto inventory pattern)

### Secondary (MEDIUM confidence)
- [sigma-rust](https://github.com/jopohl/sigma-rust) -- Rust Sigma evaluation library (API reference for struct shapes)
- [sigmars](https://crates.io/crates/sigmars) -- Alternative Rust Sigma library (Sigma 2.0 condition support)
- [Stellar Cyber ATT&CK Coverage Analyzer](https://stellarcyber.ai/mitre-attck-coverage-analyzer/) -- detection coverage gap analysis approach

### Tertiary (LOW confidence)
- Detection-as-code CI/CD patterns -- based on industry practice, not verified against specific tooling

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- serde_yaml is established; all other deps already in project
- Architecture: HIGH -- follows proven Tallow patterns (module sentinel, annotation pass, audit CLI)
- Pitfalls: HIGH -- based on direct codebase experience and known Tallow patterns
- YARA-X API shape: HIGH -- verified from official docs.rs documentation
- Sigma format: HIGH -- verified from official sigmahq.io specification
- ATT&CK coverage approach: MEDIUM -- based on industry tools, no direct ATT&CK data format verification

**Research date:** 2026-03-17
**Valid until:** 2026-04-17 (stable domain -- YARA-X and Sigma specs change slowly)
