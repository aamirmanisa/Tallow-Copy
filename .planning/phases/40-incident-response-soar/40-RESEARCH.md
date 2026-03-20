# Phase 40: Incident Response & SOAR - Research

**Researched:** 2026-03-17
**Domain:** Incident response automation, SOAR playbooks, IOC scanning, STIX/TAXII feed ingestion
**Confidence:** HIGH

## Summary

Phase 40 adds compiled SOAR playbooks, alert triage with enrichment, host-based IOC scanning, typed containment actions with @agent_task boundaries, incident timeline construction with ATT&CK mapping, and STIX/TAXII feed ingestion as first-class Tallow language primitives.

The implementation builds on Phase 38's STIX 2.1 types (already in IntelGraph/osint.rs with `stix_id()` helper, STIX bundle export, Admiralty confidence codes), Phase 39's detection rules (YARA/Sigma), Phase 30's DORA incident infrastructure (`DoraCitIncident` immutable-update pattern), and Phase 22's IOC enrichment (`ioc.enrich()` with VirusTotal/AbuseIPDB/Shodan APIs). The @agent_task permission boundary system (agent_pass.rs, E03xx codes) provides the containment action authorization framework.

**Primary recommendation:** Implement as three plans following the established module sentinel + call_function dispatch pattern in interp.rs, with new types routed through a dedicated IR module or via direct call_function dispatch (like DoraCitIncident). Use immutable-update pattern for all state-carrying types (Playbook, Alert, IncidentTimeline). Containment actions MUST validate @agent_task permissions at the type level to enforce authorization.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| IR-01 | `Playbook.compile(steps)` -- SOAR-style playbooks that compile to verified executables with typed inputs/outputs and rollback | Playbook struct with steps array, compile() validates step types/ordering, execute() runs steps with rollback on failure |
| IR-02 | `Alert.triage(source, rules)` -- automated alert triage with severity scoring, deduplication, correlation, and false positive suppression | Alert struct with triage() using enrichment from existing ioc.enrich(), severity scoring via field-based rules |
| IR-03 | `IOCScanner.scan(host, indicators)` -- host-based IOC scanning across filesystem, registry, network connections, and scheduled tasks | IOCScanner dispatches scan across fs/registry/network/process checks, returns typed ScanResult with matched indicators |
| IR-04 | `ContainmentAction.isolate(target, scope)` -- typed containment with approval workflows and audit logging | ContainmentAction struct with typed actions (network_isolate, account_disable, process_kill), enforcing @agent_task can_write/can_execute boundaries |
| IR-05 | `IncidentTimeline.build(events)` -- incident timeline from heterogeneous log sources with MITRE ATT&CK technique mapping | Timeline construction merging events by timestamp, ATT&CK technique enum with tactic/technique/sub-technique |
| IR-06 | `ThreatHunt.query(hypothesis, data_sources)` -- hypothesis-driven threat hunting with structured query execution | ThreatHunt struct with hypothesis validation, data source routing, typed result collection |
</phase_requirements>

## Standard Stack

### Core

No new Rust crate dependencies required. Phase 40 builds entirely on existing infrastructure:

| Component | Location | Purpose | Why Standard |
|-----------|----------|---------|--------------|
| Value::Struct | `src/interp.rs` | All IR types are Value::Struct with named fields | Established pattern for all Tallow types |
| Module sentinels | `src/interp.rs:1280-1297` | `__module_X__` pattern for namespace dispatch | How all capitalized types route |
| call_function dispatch | `src/interp.rs:2156+` | Static method dispatch (Type.method) | DoraCitIncident, MpcSession pattern |
| osint::dispatch | `src/stdlib/osint.rs` | STIX types, IntelGraph, IOC enrichment | Phase 22 foundation |
| agent_pass.rs | `src/agent_pass.rs` | @agent_task permission validation | Containment authorization |
| stdlib::time | `src/stdlib/time.rs` | `epoch_secs_to_iso()` for timestamps | Consistent time formatting |
| serde_json | Cargo.toml (existing) | STIX/TAXII JSON serialization | Already a dependency |
| uuid | Cargo.toml (existing) | STIX ID generation (`type--UUID`) | Already used in osint.rs |

### Supporting

| Component | Version | Purpose | When to Use |
|-----------|---------|---------|-------------|
| blake3 | 1.8 (existing) | Hash-chaining for evidence integrity | Playbook step hashing, audit log integrity |
| ureq | (existing) | HTTP client for TAXII API calls | STIX/TAXII feed ingestion |
| rand | (existing) | ID generation for incidents/playbooks | All new type constructors |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Direct interp.rs dispatch | New stdlib/ir.rs module | Separate file is cleaner but adds routing complexity; DoraCitIncident proved direct dispatch works well for <10 methods per type |
| Real TAXII HTTP client | Simulated TAXII | Real HTTP requires network in tests; simulated follows Phase 23 pattern (Tor/WireGuard) |
| YARA-X crate integration | Pattern matching simulation | Real YARA would add heavy dep; Phase 39 will handle YARA-X, Phase 40 uses IOC hash/pattern matching |

## Architecture Patterns

### Recommended Implementation Structure

All Phase 40 types implement in `src/interp.rs` call_function dispatch (like DoraCitIncident/MpcSession), not in a separate stdlib module. The types are security-domain objects, not general-purpose stdlib.

```
src/interp.rs additions:
  Module sentinels: Playbook, Alert, IOCScanner, ContainmentAction,
                    IncidentTimeline, ThreatHunt, StixBundle
  call_function: ~15 new dispatch arms
  Method dispatch: ~10 new method arms

src/stdlib/mod.rs additions:
  dispatch(): Route new type namespaces
  dispatch_method(): Route new struct methods
```

### Pattern 1: Immutable-Update Struct (Playbook, Alert, IncidentTimeline)

**What:** All stateful IR types use the immutable-update pattern (return new struct on mutation).
**When to use:** Any type where operations build up state (adding steps, adding events, etc.).
**Why:** Consistent with DoraCitIncident.set_field, MpcSession.contribute, IntelGraph.add_node.

```rust
// Playbook.compile(steps) -> Playbook with validated steps
// Playbook.add_step(playbook, step) -> new Playbook with step appended
// Playbook.execute(playbook) -> PlaybookResult with execution trace
"Playbook.compile" => {
    let steps = match positional.first() {
        Some(Value::Array(steps)) => steps.clone(),
        _ => return Err(RuntimeError::Error("Playbook.compile() requires array of steps".into())),
    };
    // Validate each step has required fields: action, target, on_failure
    let validated = validate_playbook_steps(&steps)?;
    let id = format!("playbook-{:016x}", rand::random::<u64>());
    return Ok(Value::Struct {
        name: "Playbook".to_string(),
        fields: vec![
            ("id".into(), Value::String(id)),
            ("steps".into(), Value::Array(validated)),
            ("status".into(), Value::String("compiled".into())),
            ("rollback_stack".into(), Value::Array(vec![])),
        ],
    });
}
```

### Pattern 2: Type-Level Permission Enforcement (ContainmentAction)

**What:** ContainmentAction types check @agent_task permissions at runtime.
**When to use:** Any automated response action that could be destructive.
**Why:** IR-04 requires containment actions to enforce @agent_task permission boundaries.

The containment action types are:
- `network_isolate` -- requires `can_network: true`
- `process_kill` -- requires `can_execute: true`
- `account_disable` -- requires `can_write: true`
- `file_quarantine` -- requires `can_write: true`

At the interpreter level, these check the current execution context for @agent_task annotations. If the calling function lacks the required permission, the action returns an Err (runtime enforcement complementing agent_pass.rs compile-time checks).

### Pattern 3: STIX Bundle Ingestion (Feed → Typed Objects)

**What:** StixBundle.ingest(json) parses STIX 2.1 JSON bundles into typed Value::Struct objects.
**When to use:** Converting external threat intelligence feeds into Tallow-native types.
**Why:** IR-06 and the STIX/TAXII integration requirement.

```rust
// StixBundle.ingest(json_string) -> Array of typed STIX objects
// Parses STIX 2.1 bundle JSON, converts each SDO/SRO to Value::Struct
// with the STIX type as the struct name (e.g., "StixIndicator", "StixMalware")
```

### Anti-Patterns to Avoid

- **Mutable state on types:** Never mutate a Playbook/Alert/Timeline in-place. Always return a new Value::Struct. The immutable-update pattern is established.
- **Live network calls in constructors:** Don't hit TAXII servers in `.ingest()` -- accept JSON string input. The caller is responsible for fetch.
- **Bypassing agent_pass:** ContainmentAction must not provide a way to execute dangerous operations without @agent_task authorization. The runtime check complements compile-time agent_pass.rs.
- **Separate stdlib module:** Don't create `src/stdlib/ir.rs` -- these are domain types dispatched through interp.rs call_function, consistent with DoraCitIncident, MpcSession, ZkCircuit, etc.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| STIX ID generation | Custom UUID format | Existing `stix_id()` in osint.rs | Already generates `type--UUID` format |
| Timestamp formatting | Manual ISO 8601 | `crate::stdlib::time::epoch_secs_to_iso()` | Consistent with DoraCitIncident |
| JSON serialization | Manual string building | `serde_json` | Already a dependency, handles escaping |
| IOC hash matching | Custom hash comparison | `blake3` for hashing, constant-time compare | Already available |
| HTTP for TAXII | New HTTP client code | `ureq` (existing) | Already used in osint.rs enrichment |

## Common Pitfalls

### Pitfall 1: Playbook Step Validation Too Loose
**What goes wrong:** Accepting arbitrary step structures that fail at execution time.
**Why it happens:** Playbook steps are user-defined, could contain invalid action types or missing fields.
**How to avoid:** `Playbook.compile()` must validate every step has: action (string from allowed set), target (string), on_failure (string: "rollback" | "continue" | "abort"), and optional condition.
**Warning signs:** Steps with unknown action types silently accepted.

### Pitfall 2: Containment Without Audit Trail
**What goes wrong:** Containment actions execute but aren't logged, violating IR compliance.
**Why it happens:** Forgetting to emit audit entries for destructive operations.
**How to avoid:** Every ContainmentAction method must return a result struct that includes an audit_entry field with timestamp, actor, action, target, and outcome.
**Warning signs:** ContainmentAction tests don't assert audit_entry presence.

### Pitfall 3: TAXII Feed Ingestion Without Schema Validation
**What goes wrong:** Malformed STIX JSON crashes the parser or produces invalid typed objects.
**Why it happens:** External feeds may contain non-standard extensions or missing required fields.
**How to avoid:** StixBundle.ingest() must validate `spec_version: "2.1"`, required `type` field, and `id` format (`type--UUID`). Invalid objects are skipped with warnings, not fatal errors.
**Warning signs:** Tests only use well-formed STIX JSON.

### Pitfall 4: IOCScanner Scanning Outside Declared Scope
**What goes wrong:** IOC scanner reads arbitrary filesystem paths or network state.
**Why it happens:** No boundary enforcement on scan targets.
**How to avoid:** IOCScanner.scan() takes explicit target scope (paths array for filesystem, process list for memory). On Windows, registry scanning is simulated.
**Warning signs:** Tests pass paths without validation.

### Pitfall 5: Overly Complex MITRE ATT&CK Taxonomy
**What goes wrong:** Trying to encode all 14 tactics, 200+ techniques, and 600+ sub-techniques as a huge enum.
**Why it happens:** Completeness bias.
**How to avoid:** Use string-based technique IDs (e.g., "T1059.001") with validation regex. Provide tactic mapping as a lookup function, not an enum. This is extensible without recompilation.
**Warning signs:** Giant match arm in interp.rs for every ATT&CK technique.

## Code Examples

### Example 1: Compiled SOAR Playbook

```nx
// SOAR playbook for phishing response
let steps = [
    { action: "enrich_alert", target: "alert.source_ip", on_failure: "abort" },
    { action: "check_ioc", target: "alert.attachment_hash", on_failure: "continue" },
    { action: "isolate_host", target: "alert.host", on_failure: "rollback" },
    { action: "disable_account", target: "alert.user", on_failure: "rollback" },
    { action: "notify_soc", target: "alert.id", on_failure: "continue" }
]

let playbook = Playbook.compile(steps)
let result = Playbook.execute(playbook, alert)
```

### Example 2: Alert Triage with Enrichment

```nx
let alert = Alert.new("suspicious_login", "failed SSH from 192.168.1.100")
let enriched = Alert.triage(alert, [
    { rule: "geo_anomaly", threshold: 0.8 },
    { rule: "brute_force", threshold: 5 }
])
// enriched has severity, enrichment_data, matched_rules, is_false_positive
```

### Example 3: IOC Scanning

```nx
let indicators = [
    { type: "hash_md5", value: "d41d8cd98f00b204e9800998ecf8427e" },
    { type: "hash_sha256", value: "e3b0c44298fc1c149afbf4c8996fb924..." },
    { type: "ip", value: "10.0.0.99" },
    { type: "filename", value: "evil.exe" }
]
let results = IOCScanner.scan("/var/log", indicators)
// results: Array of ScanMatch with path, indicator, match_type, timestamp
```

### Example 4: Containment with Agent Boundaries

```nx
@agent_task(id: task_id, timeout: 60.seconds, can_write: true, can_execute: true)
@legal(basis: .legitimate_interest, purpose: "incident containment")
async fn contain_threat(host: String, action: String) -> Result<ContainmentResult> {
    let containment = ContainmentAction.create(action, host)
    let result = ContainmentAction.execute(containment)
    // Audit trail automatically included in result
    Ok(result)
}
```

### Example 5: STIX/TAXII Feed Ingestion

```nx
let feed_json = fetch("https://taxii.example.com/api/collections/1/objects").text()
let bundle = StixBundle.ingest(feed_json)
let indicators = StixBundle.filter(bundle, "indicator")
let malware = StixBundle.filter(bundle, "malware")
// Each is typed Value::Struct with STIX 2.1 fields
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Manual runbook execution | SOAR compiled playbooks | 2023-2025 | Consistent response, audit trail |
| CSV/text IOC lists | STIX 2.1 typed intelligence | STIX 2.1 ratified 2021 | Machine-readable, interoperable |
| Manual TAXII polling | Automated feed ingestion | TAXII 2.1 standard | Real-time threat intelligence |
| Ad-hoc containment scripts | Typed containment with approval | SOAR maturation 2024-2025 | Auditable, reversible, authorized |

## Validation Architecture

### Test Framework

| Property | Value |
|----------|-------|
| Framework | Rust built-in `#[cfg(test)]` + `#[test]` |
| Config file | None -- Cargo.toml `[dev-dependencies]` |
| Quick run command | `cargo test --lib -- ir_ --no-default-features` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test --lib 2>&1` |

### Phase Requirements -> Test Map

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| IR-01 | Playbook.compile validates steps, execute runs with rollback | unit | `cargo test --lib -- test_playbook_ -x` | Wave 0 |
| IR-02 | Alert.triage enriches with severity scoring and dedup | unit | `cargo test --lib -- test_alert_triage -x` | Wave 0 |
| IR-03 | IOCScanner.scan matches indicators across targets | unit | `cargo test --lib -- test_ioc_scanner -x` | Wave 0 |
| IR-04 | ContainmentAction enforces @agent_task permissions | unit | `cargo test --lib -- test_containment -x` | Wave 0 |
| IR-05 | IncidentTimeline merges events with ATT&CK mapping | unit | `cargo test --lib -- test_incident_timeline -x` | Wave 0 |
| IR-06 | StixBundle.ingest parses STIX 2.1 JSON, ThreatHunt.query | unit | `cargo test --lib -- test_stix_bundle -x` | Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test --lib -- ir_ -x`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test --lib 2>&1`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps
None -- existing test infrastructure covers all phase requirements. Tests will be inline in interp.rs and osint.rs (following established pattern).

## Plan Structure Recommendation

### Plan 40-01: Compiled SOAR Playbooks and Alert Triage (IR-01, IR-02)

**Types to implement:**
- `Playbook` struct: id, steps (validated), status, rollback_stack, created_at
- `PlaybookStep` struct: action, target, on_failure, condition, timeout
- `PlaybookResult` struct: playbook_id, status, executed_steps, rollback_count, duration, audit_trail
- `Alert` struct: id, source, description, severity, enrichment_data, matched_rules, is_false_positive, timestamp
- `AlertTriageResult` struct: alert_id, severity_score, matched_rules, enrichment_results, deduplicated

**Static methods (call_function dispatch):**
- `Playbook.compile(steps)` -- validate and compile step array
- `Playbook.add_step(playbook, step)` -- immutable append
- `Playbook.execute(playbook)` -- run steps with rollback support
- `Alert.new(source, description)` -- create alert
- `Alert.triage(alert, rules)` -- enrich, score, deduplicate
- `Alert.correlate(alerts)` -- find related alerts

**Module sentinels:** Playbook, Alert

### Plan 40-02: IOC Scanning, Containment Actions (IR-03, IR-04)

**Types to implement:**
- `IOCScanner` namespace with static scan method
- `IOCIndicator` struct: type (hash_md5/hash_sha256/ip/domain/filename/registry_key), value, source
- `ScanMatch` struct: indicator, path, match_type, timestamp, confidence
- `ContainmentAction` struct: id, action_type, target, scope, status, requires_approval, audit_entry
- `ContainmentResult` struct: action_id, success, rollback_available, timestamp, audit_trail

**Static methods:**
- `IOCScanner.scan(target_path, indicators)` -- scan filesystem for IOC matches
- `IOCScanner.scan_process(indicators)` -- check running processes (simulated)
- `IOCScanner.scan_network(indicators)` -- check network connections (simulated)
- `ContainmentAction.create(action_type, target)` -- create typed action
- `ContainmentAction.execute(action)` -- execute with permission check and audit
- `ContainmentAction.rollback(result)` -- reverse a containment action

**Module sentinels:** IOCScanner, ContainmentAction

### Plan 40-03: STIX/TAXII Feed Ingestion and Threat Intelligence (IR-05, IR-06)

**Types to implement:**
- `StixBundle` struct: id, spec_version, objects (array of typed STIX structs)
- `StixIndicator`, `StixMalware`, `StixAttackPattern`, `StixThreatActor` structs
- `IncidentTimeline` struct: id, events (sorted), techniques_mapped, start_time, end_time
- `TimelineEvent` struct: timestamp, source, description, severity, technique_id
- `ThreatHunt` struct: id, hypothesis, data_sources, results, status

**Static methods:**
- `StixBundle.ingest(json_string)` -- parse STIX 2.1 bundle
- `StixBundle.filter(bundle, type_name)` -- filter objects by STIX type
- `StixBundle.export(bundle)` -- serialize back to JSON
- `IncidentTimeline.build(events)` -- construct sorted timeline
- `IncidentTimeline.map_techniques(timeline)` -- add ATT&CK mappings
- `ThreatHunt.query(hypothesis, data_sources)` -- execute hunt

**Module sentinels:** StixBundle, IncidentTimeline, ThreatHunt

## Open Questions

1. **ATT&CK Technique Granularity**
   - What we know: 14 tactics, 200+ techniques, 600+ sub-techniques
   - What's unclear: How deep to encode the taxonomy in Tallow
   - Recommendation: Use string-based technique IDs with regex validation (`T\d{4}(\.\d{3})?`), provide tactic lookup as a function, not an exhaustive enum

2. **Real vs Simulated TAXII Client**
   - What we know: TAXII 2.1 is REST over HTTPS with Collection/Channel model
   - What's unclear: Whether to simulate (like Phase 23 Tor/WireGuard) or use real HTTP
   - Recommendation: Simulate TAXII server interaction; StixBundle.ingest() takes JSON string input (caller handles HTTP fetch). This avoids test-time network dependencies

3. **Containment Action Execution**
   - What we know: Actions like process kill and network isolation are OS-specific
   - What's unclear: How deep to implement actual OS calls
   - Recommendation: Simulate all containment actions (log the action, return success struct). Real execution would require elevated privileges and is dangerous in CI. The type system and permission checking is the value, not the OS calls

## Sources

### Primary (HIGH confidence)
- Existing codebase: `src/interp.rs` (DoraCitIncident, MpcSession, IntelGraph patterns) -- direct inspection
- Existing codebase: `src/stdlib/osint.rs` (STIX export, IOC enrichment, IntelGraph) -- direct inspection
- Existing codebase: `src/agent_pass.rs` (@agent_task permission system) -- direct inspection
- OASIS TAXII 2.1 specification: https://docs.oasis-open.org/cti/taxii/v2.1/os/taxii-v2.1-os.html

### Secondary (MEDIUM confidence)
- SOAR playbook patterns: https://radiantsecurity.ai/learn/soar-playbooks-key-functions-types-examples-and-tips-for-success/
- IOC scanning patterns: https://github.com/cisagov/ioc-scanner (CISA IOC scanner)
- STIX/TAXII threat intel sharing: https://www.cyware.com/blog/what-is-the-role-of-stix-taxii-in-threat-intelligence-sharing

### Tertiary (LOW confidence)
- None -- all findings verified against codebase or official specifications

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- builds entirely on existing codebase infrastructure, no new deps
- Architecture: HIGH -- follows established DoraCitIncident/MpcSession/IntelGraph patterns
- Pitfalls: HIGH -- based on actual implementation experience in Phases 22, 28, 30

**Research date:** 2026-03-17
**Valid until:** 2026-04-17 (stable -- STIX 2.1 and SOAR patterns are mature)
