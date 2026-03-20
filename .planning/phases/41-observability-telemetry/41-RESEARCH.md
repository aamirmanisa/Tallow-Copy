# Phase 41: Observability & Telemetry - Research

**Researched:** 2026-03-17
**Domain:** OpenTelemetry instrumentation, metrics/tracing/logging, SLI/SLO tracking, anomaly detection, eBPF integration
**Confidence:** HIGH

## Summary

Phase 41 adds a complete observability layer to Tallow: an `@observable` compiler annotation that auto-injects OTel-compatible span start/end and metric recording into annotated functions, OTLP and Prometheus export with privacy-aware field redaction, SLI/SLO tracking with error budgets and burn-rate alerting, anomaly detection hooks, and eBPF-aware runtime visibility events.

The Tallow codebase already has significant observability infrastructure in `src/agent_observability.rs` (1332 lines): OtelSpan, SpanKind, SpanStatus, SpanEvent, SpanBuffer, EventStore, CheckpointStore, and IdempotencyStore — all with OTLP/JSON export and SQLite-backed persistence. Phase 41 builds on this foundation by adding a compiler pass (`@observable`), typed metric instruments, Prometheus text export, SLI/SLO primitives, anomaly detection, and eBPF event hooks. The key dependency on Phase 21 (privacy types) is satisfied — `PrivacyPass` already enforces `.redact()` requirements on private types flowing to I/O sinks, and the existing `Type::Private(_)` detection provides the field redaction needed for telemetry export.

**Primary recommendation:** Build `otel_pass.rs` following the established two-phase annotation pass pattern (collect then validate), extend `src/agent_observability.rs` for Metric/SLI/SLO types, add `stdlib/otel.tl` API stubs, and implement interpreter dispatch via the `__module_` sentinel pattern. eBPF is simulated (Linux-only, kernel dependency) with the right type shapes for future real integration.

## Standard Stack

### Core (Already in Tallow)
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| rusqlite | 0.34 (bundled) | EventStore/CheckpointStore persistence | Already used by agent_observability |
| serde_json | 1.x | OTLP/JSON span/metric export | Already in Cargo.toml |
| blake3 | 1.8 | Trace ID generation, span hashing | Already in Cargo.toml |
| rand | (std) | Span ID generation | Already used in agent_observability |

### Supporting (No new crate dependencies needed)
| Component | Implementation | Purpose | Rationale |
|-----------|---------------|---------|-----------|
| OtelSpan | Already exists | Distributed tracing spans | Extend with auto-injection via @observable |
| SpanBuffer | Already exists | Batched span collection | Extend for metric batching |
| Prometheus text format | Hand-written | `/metrics` endpoint text output | Simple format, no crate needed |
| OTLP/JSON | serde_json | Span/metric/log export to collectors | Already implemented for spans |
| Z-score anomaly detection | std math | Statistical deviation detection | Pure arithmetic, no deps |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Hand-written Prometheus format | prometheus crate | Adds 200KB+ dep for a 50-line text formatter — not worth it |
| Simulated eBPF types | aya/libbpf-rs | Real eBPF requires Linux kernel + root; simulated types preserve API shape |
| opentelemetry-rust SDK | N/A | 500KB+ dependency tree; Tallow already has its own OTel types |

**Installation:** No new dependencies required. All functionality builds on existing crates.

## Architecture Patterns

### Recommended Implementation Structure
```
src/
├── otel_pass.rs           # @observable compiler pass (NEW)
├── agent_observability.rs # Extended with Metric, SLI, SLO types (EXTEND)
├── interp.rs              # Interpreter dispatch for otel module (EXTEND)
├── lib.rs                 # Register otel_pass module (EXTEND)
stdlib/
├── otel.tl                # API stub file (NEW)
```

### Pattern 1: @observable Compiler Pass (Two-Phase Annotation Validation)
**What:** Collect all `@observable` annotations in Phase 1, validate them in Phase 2 (consistent with ZkPass, DPBudgetPass, OpsecPass patterns).
**When to use:** Every annotation pass in Tallow follows this pattern.
**Example:**
```rust
// Source: established pattern from src/zk_pass.rs, src/dp_pass.rs, src/nis2_pass.rs
pub struct OtelPass<'a> {
    program: &'a Program,
    diags: Diagnostics,
}

impl<'a> OtelPass<'a> {
    pub fn new(program: &'a Program) -> Self {
        Self { program, diags: Diagnostics::new() }
    }

    pub fn check(mut self) -> Diagnostics {
        // Phase 1: Collect @observable annotated functions
        for item in &self.program.items {
            if let Item::Fn(f) = item {
                self.check_function(f);
            }
        }
        self.diags
    }
}
```

### Pattern 2: Module Sentinel Dispatch (Interpreter)
**What:** Register `Span`, `Metric`, `SLI`, `SLO`, `Exporter`, `AlertRule`, `AnomalyDetect` as module sentinels in `interp.rs`, dispatch via `call_function("otel.method", args)`.
**When to use:** All stdlib/runtime types follow this pattern.
**Example:**
```rust
// In interp.rs eval_expr Ident branch:
"Span" => Ok(Value::String("__module_Span__".to_string())),
"Metric" => Ok(Value::String("__module_Metric__".to_string())),
"SLI" => Ok(Value::String("__module_SLI__".to_string())),
"SLO" => Ok(Value::String("__module_SLO__".to_string())),
"Exporter" => Ok(Value::String("__module_Exporter__".to_string())),
"AlertRule" => Ok(Value::String("__module_AlertRule__".to_string())),
"AnomalyDetect" => Ok(Value::String("__module_AnomalyDetect__".to_string())),
```

### Pattern 3: Immutable-Update Struct Methods
**What:** Span/Metric/SLI/SLO operations return new Value::Struct instances (consistent with MpcSession, DoraCitIncident patterns).
**When to use:** All compound types in the interpreter use immutable update.
**Example:**
```rust
// span.add_event("name", attrs) returns new span with event appended
let mut fields = existing_fields.clone();
fields.insert("events".to_string(), updated_events);
Ok(Value::Struct { name: "Span".to_string(), fields })
```

### Pattern 4: Privacy-Aware Export Redaction
**What:** When exporting spans/metrics to OTLP/Prometheus, check attribute values against `Type::Private(_)` and auto-redact before serialization.
**When to use:** Every export path where span attributes might contain private data.
**Example:**
```rust
// During OTLP JSON export, redact any attribute whose value is Private
fn redact_attributes(attrs: &Map<String, Value>) -> Map<String, Value> {
    attrs.iter().map(|(k, v)| {
        if v.is_private() { (k.clone(), Value::String("[REDACTED]".into())) }
        else { (k.clone(), v.clone()) }
    }).collect()
}
```

### Anti-Patterns to Avoid
- **Pulling in opentelemetry-rust crate:** Tallow already has its own OTel types — adding the official SDK would bloat the binary by 500KB+ and create dependency conflicts.
- **Real eBPF compilation in this phase:** eBPF requires Linux kernel, root access, and libbpf. Simulate the types and API surface; real integration is a future concern.
- **Injecting spans at IR level in codegen:** The `@observable` pass should validate and inject at AST/interpreter level. LLVM IR span injection is Phase 42+ scope.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Trace ID generation | Custom UUID | Existing `generate_trace_id()` in agent_observability.rs | Already implements 16-byte random hex |
| Span ID generation | Custom format | Existing `generate_span_id()` in agent_observability.rs | Already implements 8-byte random hex |
| Span buffering | New buffer type | Existing `SpanBuffer` in agent_observability.rs | Already has flush/drain/size_limit |
| OTLP JSON format | Custom serializer | Existing `to_otlp_json()` on OtelSpan | Already implemented |
| Unix nanosecond timestamps | Custom time code | Existing `now_unix_nano()` | Already correct |
| Event sourcing | New event system | Existing `EventStore` + `AgentEvent` | SQLite-backed, append-only |

**Key insight:** ~60% of the OTel infrastructure already exists in `agent_observability.rs`. Phase 41 extends it (Metrics, SLI/SLO, anomaly detection, Prometheus format) rather than rebuilding.

## Common Pitfalls

### Pitfall 1: Cardinality Explosion in Metrics
**What goes wrong:** High-cardinality label values (user IDs, URLs, request bodies) create millions of unique time series, exhausting memory.
**Why it happens:** Developers add per-request identifiers as metric labels.
**How to avoid:** OtelPass should warn (W-level) if metric labels reference `private` types. Enforce cardinality limits in Metric constructor (max 1000 unique label combinations by default).
**Warning signs:** Metric storage growing linearly with request count.

### Pitfall 2: Privacy Leakage in Span Attributes
**What goes wrong:** Private types (Email, Name, IP) leak into span attributes and get exported to external collectors.
**Why it happens:** Developers add debugging context to spans without considering GDPR implications.
**How to avoid:** The @observable pass should detect private-typed values in span attribute expressions and require `.redact()` or `.hash()`. The export pipeline should also auto-redact as a defense-in-depth layer.
**Warning signs:** Compile warning on private types used as span attributes without explicit redaction.

### Pitfall 3: SLO Error Budget Math Off by One
**What goes wrong:** Error budget calculations use wrong denominators or time windows, leading to false alerts or missed violations.
**Why it happens:** Confusion between "9s" (99.9%) and fractional error rates, or incorrect rolling window aggregation.
**How to avoid:** Use Google SRE's canonical formulas: `error_budget = 1.0 - slo_target`, `burn_rate = error_rate / error_budget`. Always use configurable lookback windows (1h fast-burn, 6h slow-burn).
**Warning signs:** Alerts fire on normal traffic patterns.

### Pitfall 4: eBPF Simulation vs Reality Gap
**What goes wrong:** Simulated eBPF types compile and run but don't actually produce kernel-level events.
**Why it happens:** Real eBPF requires Linux + root + libbpf + compiled BPF bytecode.
**How to avoid:** Document clearly that eBPF types are API-shape stubs. Emit a W-level warning when eBPF functions are called: "eBPF simulation mode — no kernel events emitted." Feature-gate real eBPF behind `ebpf` feature flag.
**Warning signs:** Users expecting kernel tracepoint data and getting nothing.

### Pitfall 5: Prometheus Text Format Quoting
**What goes wrong:** Label values containing `"`, `\`, or newlines break Prometheus scraping.
**Why it happens:** Missing or incorrect escaping in text format output.
**How to avoid:** Always escape label values per the Prometheus specification: `\n` → `\\n`, `"` → `\"`, `\` → `\\`.
**Warning signs:** Prometheus scrape errors in target health.

## Code Examples

### @observable Annotation Validation
```rust
// Source: established pattern from src/cra_pass.rs, src/ai_act_pass.rs
fn check_function(&mut self, f: &FnDecl) {
    let obs_ann = f.annotations.iter().find(|a| a.name == "observable");
    let Some(ann) = obs_ann else { return };

    // Validate required fields
    let has_name = ann.args.iter().any(|a| a.name == "name" || a.name == "span_name");
    if !has_name {
        // Use function name as default span name — not an error
    }

    // Check for metrics configuration
    let has_metrics = ann.args.iter().any(|a| a.name == "metrics");
    let has_histogram = ann.args.iter().any(|a| a.name == "histogram");

    // Warn if function has private params without redaction strategy
    for param in &f.params {
        if self.param_is_private(param) {
            self.diags.push(Diagnostic::warning(
                "W2100",
                format!("@observable function `{}` has private parameter `{}` — span attributes will be auto-redacted", f.name, param.name),
                ann.span,
            ));
        }
    }
}
```

### Prometheus Text Format Export
```rust
// Source: Prometheus exposition format specification
fn to_prometheus_text(metrics: &[MetricValue]) -> String {
    let mut out = String::new();
    for m in metrics {
        out.push_str(&format!("# HELP {} {}\n", m.name, m.description));
        out.push_str(&format!("# TYPE {} {}\n", m.name, m.metric_type));
        match &m.value {
            MetricKind::Counter(v) => {
                out.push_str(&format!("{}{} {}\n", m.name, format_labels(&m.labels), v));
            }
            MetricKind::Gauge(v) => {
                out.push_str(&format!("{}{} {}\n", m.name, format_labels(&m.labels), v));
            }
            MetricKind::Histogram { buckets, sum, count } => {
                for (le, c) in buckets {
                    out.push_str(&format!("{}_bucket{{le=\"{}\"{}}} {}\n",
                        m.name, le, format_extra_labels(&m.labels), c));
                }
                out.push_str(&format!("{}_sum{} {}\n", m.name, format_labels(&m.labels), sum));
                out.push_str(&format!("{}_count{} {}\n", m.name, format_labels(&m.labels), count));
            }
        }
    }
    out
}
```

### SLI/SLO Error Budget Calculation
```rust
// Source: Google SRE Workbook — Alerting on SLOs
struct SloTracker {
    target: f64,        // e.g. 0.999 for 99.9%
    window_secs: u64,   // compliance window (e.g. 30 days = 2592000)
    total_events: u64,
    bad_events: u64,
}

impl SloTracker {
    fn error_budget(&self) -> f64 {
        1.0 - self.target // 0.001 for 99.9%
    }

    fn error_rate(&self) -> f64 {
        if self.total_events == 0 { return 0.0; }
        self.bad_events as f64 / self.total_events as f64
    }

    fn burn_rate(&self) -> f64 {
        let budget = self.error_budget();
        if budget == 0.0 { return f64::INFINITY; }
        self.error_rate() / budget
    }

    fn budget_remaining(&self) -> f64 {
        let budget = self.error_budget();
        let consumed = self.error_rate();
        ((budget - consumed) / budget).max(0.0)
    }
}
```

### Z-Score Anomaly Detection
```rust
// Source: standard statistical method
fn z_score_detect(values: &[f64], threshold: f64) -> Vec<(usize, f64)> {
    if values.len() < 2 { return vec![]; }
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / values.len() as f64;
    let stddev = variance.sqrt();
    if stddev < f64::EPSILON { return vec![]; }

    values.iter().enumerate()
        .filter_map(|(i, v)| {
            let z = (v - mean).abs() / stddev;
            if z > threshold { Some((i, z)) } else { None }
        })
        .collect()
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Manual span instrumentation | Annotation-driven auto-instrumentation | OTel 1.0 (2021+) | 10x less boilerplate |
| Prometheus-only metrics | OTLP unified protocol for all signals | OTLP 1.0 stable (2023) | Single export path for traces + metrics + logs |
| Static thresholds for alerts | Multi-window burn-rate SLO alerting | Google SRE Book v2 (2018+) | Fewer false positives, actionable alerts |
| grep-based log analysis | Structured logging with trace context | OTel Logs stable (2024) | Correlated signals across traces, metrics, logs |
| tcpdump/strace for kernel visibility | eBPF programs for kernel tracing | eBPF mainstream (2020+) | Zero-overhead, safe kernel instrumentation |

**Deprecated/outdated:**
- OpenCensus: Merged into OpenTelemetry (2019), no longer maintained
- StatsD protocol: Superseded by OTLP for modern systems
- Zipkin format: Still supported but OTLP is the standard

## Error Code Allocation

Following the established pattern (E01xx=legal, E02xx=privacy, ..., E18xx=MPC):

| Code | Type | Meaning |
|------|------|---------|
| E2100 | Error | @observable annotation missing required field |
| E2101 | Error | Invalid metric type (must be counter/histogram/gauge) |
| E2102 | Error | SLO target out of range (must be 0.0 < target < 1.0) |
| E2103 | Error | Alert condition references undefined metric |
| E2104 | Error | eBPF hook references invalid tracepoint |
| W2100 | Warning | @observable function has private parameter — auto-redacted |
| W2101 | Warning | High-cardinality label on metric (private type as label) |
| W2102 | Warning | eBPF simulation mode — no kernel events emitted |
| W2103 | Warning | SLO burn rate > 1.0 — error budget exhausting |

## Requirement-to-Implementation Mapping

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| OTEL-01 | `Span.start(name, attributes)` / `.end()` — OTel distributed tracing with automatic context propagation | Extend existing OtelSpan in agent_observability.rs; add interpreter dispatch via `__module_Span__` sentinel; @observable auto-injects start/end |
| OTEL-02 | `Metric.counter(name)` / `.histogram(name)` / `.gauge(name)` — typed metric instruments with cardinality management | New MetricInstrument struct in agent_observability.rs; MetricRegistry for cardinality tracking; interpreter dispatch via `__module_Metric__` |
| OTEL-03 | `Log.structured(level, message, fields)` — structured logging with trace context injection and privacy-aware redaction | Extend existing tallow.log stdlib with trace_id/span_id injection; privacy pass already handles private types in log sinks |
| OTEL-04 | `Exporter.otlp(endpoint)` / `.prometheus()` / `.jaeger()` — telemetry export with batching and retry | Extend SpanBuffer for metric batching; add Prometheus text format output; OTLP JSON already exists via to_otlp_json() |
| OTEL-05 | `AlertRule.define(metric, condition, action)` — typed alert rules with suppression, grouping, and routing | New AlertRule struct; interpreter dispatch; compile-time validation of metric references in otel_pass |
| OTEL-06 | `SLI.define(metric, threshold)` / `SLO.track(sli, target)` — SLI/SLO with error budget and burn rate alerting | New SliDefinition/SloTracker structs; Google SRE burn-rate formulas; interpreter dispatch |
| OTEL-07 | `AnomalyDetect.monitor(metric, model)` — real-time anomaly detection (z-score, MAD, Holt-Winters) | New AnomalyDetector with z-score/MAD models; pure math, no external deps |
| OTEL-08 | `TraceSampler.configure(strategy)` — intelligent trace sampling (head/tail, priority, rate-limiting) | Sampling strategy enum in SpanBuffer; head sampling via trace ID hash; priority via attribute flag |
| OTEL-09 | `CorrelationEngine.link(traces, metrics, logs)` — automatic signal correlation by shared context | Link via trace_id/span_id in all three signal types; correlation query returns unified view |
| OTEL-10 | `HealthCheck.define(service, checks)` — typed health checks with dependency mapping and circuit breaking | New HealthCheck struct with circuit breaker state machine; interpreter dispatch |
</phase_requirements>

**Note on scope:** The orchestrator specified OTEL-01 through OTEL-06 as the primary requirements for this phase. OTEL-07 through OTEL-10 are also defined in REQUIREMENTS.md and should be addressed. The 3-plan structure maps naturally to:
- Plan 1 (OTEL-01, OTEL-02, OTEL-03): @observable pass + Span/Metric/Log types
- Plan 2 (OTEL-04, OTEL-08, OTEL-09): Export (OTLP/Prometheus/Jaeger), sampling, correlation
- Plan 3 (OTEL-05, OTEL-06, OTEL-07, OTEL-10): AlertRule, SLI/SLO, anomaly detection, health checks

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust built-in (`#[test]`) + integration tests |
| Config file | `Cargo.toml` `[dev-dependencies]` section |
| Quick run command | `RUST_MIN_STACK=8388608 cargo test otel --lib` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test --lib` |

### Phase Requirements -> Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| OTEL-01 | Span.start/end with context propagation | unit | `RUST_MIN_STACK=8388608 cargo test otel_pass --lib -x` | No — Wave 0 |
| OTEL-02 | Metric counter/histogram/gauge with cardinality | unit | `RUST_MIN_STACK=8388608 cargo test metric --lib -x` | No — Wave 0 |
| OTEL-03 | Structured logging with trace context | unit | `RUST_MIN_STACK=8388608 cargo test structured_log --lib -x` | No — Wave 0 |
| OTEL-04 | OTLP/Prometheus/Jaeger export | unit | `RUST_MIN_STACK=8388608 cargo test exporter --lib -x` | No — Wave 0 |
| OTEL-05 | AlertRule typed rules | unit | `RUST_MIN_STACK=8388608 cargo test alert_rule --lib -x` | No — Wave 0 |
| OTEL-06 | SLI/SLO error budget burn rate | unit | `RUST_MIN_STACK=8388608 cargo test slo --lib -x` | No — Wave 0 |
| OTEL-07 | Anomaly detection z-score/MAD | unit | `RUST_MIN_STACK=8388608 cargo test anomaly --lib -x` | No — Wave 0 |
| OTEL-08 | Trace sampling strategies | unit | `RUST_MIN_STACK=8388608 cargo test sampler --lib -x` | No — Wave 0 |
| OTEL-09 | Signal correlation engine | unit | `RUST_MIN_STACK=8388608 cargo test correlation --lib -x` | No — Wave 0 |
| OTEL-10 | Health checks with circuit breaker | unit | `RUST_MIN_STACK=8388608 cargo test health_check --lib -x` | No — Wave 0 |

### Sampling Rate
- **Per task commit:** `RUST_MIN_STACK=8388608 cargo test otel --lib`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test --lib`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] `src/otel_pass.rs` — @observable annotation validation (E21xx, W21xx)
- [ ] Tests in `src/otel_pass.rs` — covers OTEL-01 through OTEL-03
- [ ] Extended tests in `src/agent_observability.rs` — covers OTEL-02 (Metric), OTEL-06 (SLI/SLO), OTEL-07 (anomaly)
- [ ] `stdlib/otel.tl` — API stub file for Span/Metric/SLI/SLO/Exporter types
- [ ] Interpreter dispatch additions in `src/interp.rs` — module sentinels and call routing

## Open Questions

1. **eBPF scope boundary**
   - What we know: eBPF requires Linux kernel + root + libbpf. Tallow targets Windows/macOS too.
   - What's unclear: Should eBPF types be behind a feature flag or always compiled with simulation?
   - Recommendation: Always compile the types (simulation mode), feature-gate real eBPF behind `ebpf` feature. Emit W2102 warning at runtime when simulation mode is active.

2. **OTLP transport: gRPC vs HTTP**
   - What we know: OTLP supports both gRPC and HTTP/protobuf and HTTP/JSON.
   - What's unclear: Should we simulate gRPC transport or just use HTTP/JSON?
   - Recommendation: HTTP/JSON only (already have serde_json). gRPC would require tonic/prost dependency tree. Simulated gRPC matches Phase 23's pattern.

3. **Metric storage persistence**
   - What we know: Spans already use SQLite via EventStore. Metrics need aggregation over time windows.
   - What's unclear: Should metrics persist to SQLite or remain in-memory only?
   - Recommendation: In-memory with periodic snapshot to SQLite (consistent with SpanBuffer flush pattern). Keeps fast path allocation-free.

## Sources

### Primary (HIGH confidence)
- Existing `src/agent_observability.rs` — 1332 lines of OTel span types, SpanBuffer, EventStore, CheckpointStore, IdempotencyStore with 42 tests
- Existing `src/privacy_pass.rs` — Privacy type flow analysis with `Type::Private(_)` detection and redaction enforcement
- Existing compiler pass patterns — 20+ passes in `src/*_pass.rs` all following two-phase collect-then-validate pattern
- [OTLP Specification 1.10.0](https://opentelemetry.io/docs/specs/otlp/) — Protocol definition for traces, metrics, logs export
- [Prometheus Exposition Formats](https://prometheus.io/docs/instrumenting/exposition_formats/) — Text format specification for `/metrics` endpoint
- [Google SRE Workbook — Alerting on SLOs](https://sre.google/workbook/alerting-on-slos/) — Multi-window, multi-burn-rate alerting

### Secondary (MEDIUM confidence)
- [OpenTelemetry Rust SDK](https://opentelemetry.io/docs/languages/rust/) — Reference for API design (v0.30.0 with stable Metrics SDK)
- [OpenTelemetry Metrics Data Model](https://opentelemetry.io/docs/specs/otel/metrics/data-model/) — Counter, Histogram, Gauge semantics
- [Google Cloud — Alerting on Budget Burn Rate](https://docs.google.com/stackdriver/docs/solutions/slo-monitoring/alerting-on-budget-burn-rate) — Burn rate formula and threshold recommendations

### Tertiary (LOW confidence — needs validation)
- eBPF + Rust observability patterns — multiple blog posts describe aya/libbpf-rs integration but real implementation deferred to future phase

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — builds entirely on existing infrastructure, no new dependencies
- Architecture: HIGH — follows 20+ established pass patterns in the codebase
- Pitfalls: HIGH — well-documented in OTel/SRE community
- eBPF: LOW — simulated only, real integration requires future work

**Research date:** 2026-03-17
**Valid until:** 2026-04-17 (stable domain, OTel spec changes slowly)
