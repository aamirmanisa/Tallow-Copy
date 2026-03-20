# Phase 44: Safety-Critical & IoT - Research

**Researched:** 2026-03-17
**Domain:** Safety-critical systems (IEC 61508, ISO 26262), MISRA-equivalent static analysis, ICS/SCADA protocols, firmware security
**Confidence:** HIGH

## Summary

Phase 44 adds safety-critical systems and IoT capabilities to Tallow: SIL/ASIL safety integrity types with compiler-enforced call-graph safety level ordering, bounded loop annotations (`bounded_by(N)`), stack-only memory enforcement (`@no_heap`, `@no_recursion`), MISRA-equivalent static analysis rules, ICS protocol types (Modbus/DNP3/OPC-UA) with message validation, firmware signing with anti-rollback, and secure OTA updates.

The implementation follows well-established patterns from the existing Tallow compiler pass architecture. Safety annotations (`@no_heap`, `@no_recursion`, `bounded_by(N)`) use the same AST `Annotation` struct and two-phase collect-then-validate approach used by ContractPass (E13xx), CraPass (E19xx), and HwSafetyPass (E17xx). ICS protocols and firmware signing are implemented as interpreter module sentinels (`__module_Modbus__`, `__module_Watchdog__`, etc.) using the same dispatch pattern as DoraCitIncident, ZkCircuit, and MeshNode.

**Primary recommendation:** Use E21xx error code range for safety pass, E22xx for IoT pass. Implement as two new compiler passes (`safety_pass.rs` for SAFETY-01 through SAFETY-06, `iot_pass.rs` for IOT-01 through IOT-04) plus interpreter module dispatches for runtime types.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| SAFETY-01 | `SIL<N>` type (N=1..4) -- IEC 61508 safety integrity level; higher SIL cannot depend on lower without explicit downgrade | Safety level lattice with call-graph validation in safety_pass.rs; reuse @safety_critical annotation from Phase 32 roadmap |
| SAFETY-02 | `ASIL<Level>` type (A/B/C/D) -- ISO 26262 automotive safety with decomposition rules | ASIL ordering (QM < A < B < C < D) with decomposition validation; share lattice infrastructure with SIL |
| SAFETY-03 | `Redundancy.vote(channels, strategy: .tmr)` -- N-modular redundancy as language primitives | Interpreter module dispatch for Redundancy type; TMR/2oo3/weighted voting strategies |
| SAFETY-04 | `Watchdog.configure(timeout, action)` -- watchdog timer with deadlock detection | Interpreter module dispatch for Watchdog type; simulated timer with heartbeat pattern |
| SAFETY-05 | `StateMachine.define(states, transitions)` -- verified state machines with exhaustive transitions | Interpreter module dispatch; validate all states reachable, no deadlocks, all transitions declared |
| SAFETY-06 | `FailSafe.define(condition, safe_state)` -- automatic safe state transitions on error | Interpreter module dispatch; condition evaluation triggers safe_state callback |
| IOT-01 | `FirmwareSigner.sign(image, key)` / `FirmwareVerify.check(image, cert)` -- firmware signing with anti-rollback | Interpreter module dispatch; Ed25519 signing (real crate already available); monotonic version counter |
| IOT-02 | `SecureOta.update(device, image)` -- secure OTA with delta updates, integrity verification, auto-rollback | Interpreter module dispatch; A/B bank simulation; BLAKE3 integrity; version counter check |
| IOT-03 | `DeviceIdentity.provision(device, cert)` -- X.509 device identity with renewal/revocation | Interpreter module dispatch; reuse X.509 cert simulation from Phase 29 (KINF-04) |
| IOT-04 | `LightweightCrypto.encrypt(data, algo: .ascon)` -- ASCON/PHOTON/GIFT for constrained devices | Interpreter module dispatch; ASCON-AEAD128 simulated via BLAKE3 (correct API shape, NIST SP 800-232) |
</phase_requirements>

## Standard Stack

### Core (Already in Tallow)
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| blake3 | 1.8 | Integrity hashing for firmware images, OTA | Already a dependency, fastest hash |
| ed25519-dalek | 2.2 | Firmware image signing | Already a dependency, real crypto |
| rand | (std) | Nonce generation for lightweight crypto | Already available |

### Supporting (No New Dependencies Needed)
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| aes-gcm | 0.10 | Fallback AEAD for non-constrained paths | Already a dependency |
| chacha20poly1305 | 0.10 | Alternative AEAD | Already a dependency |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Simulated ASCON | ascon-aead crate | Real ASCON impl but adds dependency; simulate for now (consistent with AEGIS pattern from Phase 29) |
| Simulated Modbus parsing | tokio-modbus crate | Heavy async dep; simulate protocol framing with byte validation |
| Simulated DNP3 | dnp3-rs / rodbus | Adds ~50KB binary weight; simulate protocol structure |

**Installation:**
```bash
# No new dependencies required -- all safety/IoT features use existing crates + simulation
```

## Architecture Patterns

### Recommended Project Structure
```
src/
├── safety_pass.rs       # E21xx: SIL/ASIL lattice, @no_heap, @no_recursion, bounded_by, MISRA rules
├── iot_pass.rs          # E22xx: firmware signing validation, OTA integrity, device identity checks (optional)
├── interp.rs            # Module sentinels + dispatch for runtime types
└── stdlib/              # No new stdlib files needed -- all dispatch in interp.rs
```

### Pattern 1: Safety Level Lattice (Compiler Pass)
**What:** SIL and ASIL types form a lattice; functions annotated with higher safety levels cannot call functions with lower safety levels without explicit `@safety_downgrade` annotation.
**When to use:** Any function marked `@safety_critical(level: .sil_4)` or `@safety_critical(level: .asil_d)`
**Example:**
```rust
// In safety_pass.rs -- follows ContractPass two-phase pattern

// Phase 0: Collect all function safety levels from annotations
// Phase 1: Walk call graph, verify no upward safety calls without downgrade

const SIL_ORDER: &[&str] = &["sil_1", "sil_2", "sil_3", "sil_4"];
const ASIL_ORDER: &[&str] = &["qm", "asil_a", "asil_b", "asil_c", "asil_d"];

fn safety_level_ord(level: &str) -> Option<u8> {
    SIL_ORDER.iter().position(|&s| s == level).map(|p| p as u8)
        .or_else(|| ASIL_ORDER.iter().position(|&s| s == level).map(|p| p as u8))
}
```

### Pattern 2: Annotation-Based Restriction Enforcement
**What:** `@no_heap` and `@no_recursion` use the same annotation scan + body walk pattern as `@mte_tagged` in HwSafetyPass.
**When to use:** Functions in safety-critical paths that must guarantee stack-only execution.
**Example:**
```rust
// @no_heap: scan function body for heap-allocating patterns
const HEAP_PATTERNS: &[&str] = &[
    "malloc", "realloc", "calloc", "free",
    "Vec", "Map", "Set", "Box", "String", // Tallow heap types
    "push", "insert", "append", // mutation methods that may allocate
];

// @no_recursion: build intra-function call graph, detect cycles
// Walk AST collecting all function calls, check if any call target
// transitively reaches the annotated function
```

### Pattern 3: Module Sentinel Dispatch (Interpreter)
**What:** Runtime types (Modbus, Watchdog, StateMachine, etc.) use `__module_X__` sentinel pattern.
**When to use:** All SAFETY-03 through SAFETY-06 and IOT-01 through IOT-04 types.
**Example:**
```rust
// In interp.rs identifier resolution:
"Modbus" => Ok(Value::String("__module_Modbus__".to_string())),
"Watchdog" => Ok(Value::String("__module_Watchdog__".to_string())),
"StateMachine" => Ok(Value::String("__module_StateMachine__".to_string())),
"FailSafe" => Ok(Value::String("__module_FailSafe__".to_string())),
"Redundancy" => Ok(Value::String("__module_Redundancy__".to_string())),
"FirmwareSigner" => Ok(Value::String("__module_FirmwareSigner__".to_string())),
"SecureOta" => Ok(Value::String("__module_SecureOta__".to_string())),
"DeviceIdentity" => Ok(Value::String("__module_DeviceIdentity__".to_string())),
"LightweightCrypto" => Ok(Value::String("__module_LightweightCrypto__".to_string())),
```

### Pattern 4: bounded_by(N) Loop Annotation
**What:** A new annotation on for/while loops that limits maximum iterations. The safety pass validates that loops inside `@safety_critical` functions have `bounded_by` annotations.
**When to use:** All loops in SIL 3/4 or ASIL C/D functions.
**Implementation approach:** Parse `bounded_by(N)` as a function-level annotation that names the loop variable (or use statement-level annotation if parser supports it). The safety pass warns if loops in high-SIL functions lack bounds. At runtime, the interpreter enforces the bound as a hard limit.

### Anti-Patterns to Avoid
- **Don't add new Rust crate dependencies** for ICS protocols -- simulate the protocol framing (consistent with WireGuard/Tor simulation pattern from Phase 23)
- **Don't implement real OTA firmware flashing** -- simulate the update lifecycle (download, verify, stage, switch, health-check, rollback)
- **Don't create separate stdlib .rs files** for each ICS protocol -- keep all dispatch in interp.rs call_function handler (consistent with DoraCitIncident pattern)

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Firmware signing | Custom signing scheme | ed25519-dalek (already dep) | Proven Ed25519 with real key generation |
| Image integrity | Custom hash | blake3 (already dep) | Fastest hash, already used throughout |
| Version ordering | String comparison | Numeric u64 monotonic counter | Anti-rollback must be strictly monotonic |
| ASIL decomposition | Full ISO 26262 Part 9 | Simple rule table | Full decomp requires TUV-grade verification -- provide building blocks |
| Modbus CRC-16 | Manual bit-shifting | Table-based CRC-16/Modbus | Well-known polynomial 0xA001 |

**Key insight:** Safety-critical features are about compile-time enforcement (preventing bad patterns), not runtime execution. The compiler passes do the heavy lifting; runtime types are thin wrappers demonstrating correct API shapes.

## Common Pitfalls

### Pitfall 1: Safety Level Transitivity
**What goes wrong:** Checking only direct calls misses transitive safety violations (A calls B calls C, where A is SIL 4 and C is SIL 1).
**Why it happens:** Single-pass call graph analysis without transitive closure.
**How to avoid:** Build function-to-function call graph in Phase 0, then compute transitive closure. For each `@safety_critical` function, verify all reachable callees have equal or higher safety level.
**Warning signs:** Tests pass for direct calls but miss indirect violations.

### Pitfall 2: Annotation Scope for bounded_by
**What goes wrong:** `bounded_by(N)` applied at function level doesn't distinguish between multiple loops in the same function.
**Why it happens:** The Tallow annotation system currently attaches to functions, not individual statements.
**How to avoid:** Use `bounded_by(N)` as a function-level annotation that applies to ALL loops in the function. If a function has multiple loops, the bound applies to each independently. This is the MISRA approach (all loops must be bounded) and avoids parser changes.
**Warning signs:** Users expect per-loop bounds but get function-level bounds.

### Pitfall 3: False Positive Heap Detection
**What goes wrong:** `@no_heap` flags string literals or struct creation as heap allocation.
**Why it happens:** Pattern matching on "String" catches type declarations, not just allocations.
**How to avoid:** Allowlist const/literal expressions. Only flag dynamic operations: `.push()`, `.insert()`, `Vec`, `Map`, `Set` constructor calls, and explicit `malloc`/`new` patterns.
**Warning signs:** Every function with string parameters triggers warnings.

### Pitfall 4: ICS Protocol Byte Order
**What goes wrong:** Modbus uses big-endian for registers but little-endian for some function codes.
**Why it happens:** Mixed endianness is a Modbus specification quirk.
**How to avoid:** Explicitly document and enforce byte order per protocol operation. Modbus registers are big-endian (network byte order). DNP3 uses little-endian.

### Pitfall 5: Watchdog Timer in Single-Threaded Interpreter
**What goes wrong:** Watchdog timeout can't fire during blocking operations in the tree-walking interpreter.
**Why it happens:** No preemptive scheduling in the interpreter.
**How to avoid:** Simulate watchdog as a check-counter pattern: every N eval_expr calls, check if timeout has elapsed. This is consistent with how `@agent_task` timeout is handled.

## Code Examples

### SIL/ASIL Safety Level Types
```nx
// Source: Phase 44 design, IEC 61508 / ISO 26262

@safety_critical(level: .sil_4)
fn emergency_shutdown(reactor: Reactor) -> Result<()> {
    // Can only call SIL 3+ or SIL 4 functions
    reactor.scram()  // must be @safety_critical(level: .sil_4)
}

@safety_critical(level: .sil_2)
fn log_temperature(sensor: Sensor) -> f64 {
    sensor.read()
}

@safety_critical(level: .sil_4)
fn monitor_critical(sensor: Sensor) -> Result<()> {
    let temp = log_temperature(sensor)
    // E2100: calling SIL 2 function from SIL 4 context
    // Fix: upgrade log_temperature to SIL 4 or add @safety_downgrade
}
```

### @no_heap and @no_recursion
```nx
// Source: MISRA C Dir 4.12 (no dynamic memory), Rule 17.2 (no recursion)

@no_heap
@no_recursion
@safety_critical(level: .asil_d)
fn brake_controller(pressure: f64) -> f64 {
    // Only stack-allocated values allowed
    let factor = 0.95
    let result = pressure * factor
    // Vec.new() here would be E2102: heap allocation in @no_heap function
    // Calling self recursively would be E2103: recursion in @no_recursion function
    result
}
```

### bounded_by Loop Annotation
```nx
// Source: Safety-critical bounded iteration requirement

@safety_critical(level: .sil_3)
@bounded_by(1000)
fn process_sensors(readings: []f64) -> f64 {
    var sum = 0.0
    for r in readings {
        // bounded_by(1000) ensures loop runs at most 1000 iterations
        sum = sum + r
    }
    sum / readings.len as f64
}
```

### Modbus Protocol Type
```nx
// Source: Modbus specification, function codes 01-16

let client = Modbus.tcp("192.168.1.100:502")
let registers = client.read_holding_registers(
    unit_id: 1,
    address: 0x0000,
    count: 10
)

// Write single register
client.write_single_register(
    unit_id: 1,
    address: 0x0010,
    value: 1234
)

// Message validation: function code, address range, count limits enforced at type level
```

### Firmware Signing
```nx
// Source: OTA security best practices

let signer = FirmwareSigner.new(key: keypair.private)
let signed = signer.sign(
    image: firmware_bytes,
    version: 42,    // monotonic counter
    metadata: { device: "sensor-v3", board: "stm32f4" }
)

// Verify before flashing
let ok = FirmwareVerify.check(
    image: signed,
    cert: device_cert
)
// Returns Result with version check (anti-rollback) + signature verification
```

### Watchdog and StateMachine
```nx
// Source: IEC 61508 watchdog patterns

let wd = Watchdog.configure(
    timeout: 500.ms,
    action: .reset     // .reset | .safe_state | .log
)
wd.kick()  // heartbeat -- must be called within timeout

// Verified state machine
let traffic = StateMachine.define(
    states: [.red, .yellow, .green],
    initial: .red,
    transitions: [
        (.red, .green),
        (.green, .yellow),
        (.yellow, .red)
    ]
)
traffic.transition(.green)  // valid
traffic.transition(.yellow) // E: invalid from .red -- must go to .green first
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| MISRA checked by external tool | Compiler-integrated MISRA-equivalent rules | Tallow Phase 44 | No separate tooling needed |
| SIL levels in documentation only | SIL/ASIL as type-level annotations | Tallow Phase 44 | Compiler-enforced safety contracts |
| ICS protocols via raw TCP | Typed protocol types with validation | Tallow Phase 44 | Message format errors caught at parse time |
| Firmware signing via external tool | Language-native FirmwareSigner type | Tallow Phase 44 | Signing integrated into build pipeline |
| ASCON draft | NIST SP 800-232 finalized (Aug 2025) | 2025 | Standard lightweight AEAD for IoT |

**Deprecated/outdated:**
- PHOTON/GIFT: ASCON won NIST competition; PHOTON/GIFT are secondary choices. Implement ASCON as primary, keep PHOTON/GIFT as named alternatives (simulated).

## Open Questions

1. **Statement-level annotations for bounded_by**
   - What we know: Current parser supports function-level annotations only
   - What's unclear: Whether `bounded_by(N)` should annotate individual loops or the entire function
   - Recommendation: Function-level annotation (simpler, no parser changes, consistent with MISRA "all loops must be bounded" approach). The annotation applies to every loop in the function.

2. **ASIL decomposition rules complexity**
   - What we know: ISO 26262-9 Clause 5 defines decomposition with independence requirements
   - What's unclear: How deep to implement decomposition validation
   - Recommendation: Implement basic ordering (QM < A < B < C < D) and call-graph validation. Full decomposition with common-cause failure analysis is out of scope for this phase.

3. **Error code range allocation**
   - What we know: E19xx = CRA, E20xx = NIS2. E21xx and E22xx appear unused.
   - Recommendation: E21xx for safety pass (SAFETY-01 through SAFETY-06), E22xx reserved for IoT pass if a separate pass is warranted (likely not needed -- firmware validation can be in safety_pass.rs).

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust #[test] (built-in) |
| Config file | Cargo.toml |
| Quick run command | `cargo test safety_pass --lib -- --test-threads=1` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test -- --test-threads=1` |

### Phase Requirements -> Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| SAFETY-01 | SIL lattice ordering prevents lower-SIL calls | unit | `cargo test safety_pass::tests::sil_level_ordering -x` | Wave 0 |
| SAFETY-02 | ASIL lattice ordering with decomposition | unit | `cargo test safety_pass::tests::asil_level_ordering -x` | Wave 0 |
| SAFETY-03 | Redundancy.vote with TMR/2oo3 | unit | `cargo test interp::tests::redundancy_vote -x` | Wave 0 |
| SAFETY-04 | Watchdog.configure with timeout detection | unit | `cargo test interp::tests::watchdog_configure -x` | Wave 0 |
| SAFETY-05 | StateMachine with verified transitions | unit | `cargo test interp::tests::state_machine_verified -x` | Wave 0 |
| SAFETY-06 | FailSafe with safe state transition | unit | `cargo test interp::tests::fail_safe_define -x` | Wave 0 |
| IOT-01 | FirmwareSigner sign + verify | unit | `cargo test interp::tests::firmware_sign_verify -x` | Wave 0 |
| IOT-02 | SecureOta with anti-rollback | unit | `cargo test interp::tests::secure_ota_update -x` | Wave 0 |
| IOT-03 | DeviceIdentity provisioning | unit | `cargo test interp::tests::device_identity_provision -x` | Wave 0 |
| IOT-04 | LightweightCrypto ASCON encrypt/decrypt | unit | `cargo test interp::tests::lightweight_crypto_ascon -x` | Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test safety_pass --lib -- --test-threads=1`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test -- --test-threads=1`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] `src/safety_pass.rs` -- new file covering SAFETY-01, SAFETY-02, and annotation validation (@no_heap, @no_recursion, bounded_by)
- [ ] MISRA-equivalent rules integrated into safety_pass.rs (SAFETY-03 through SAFETY-06 are runtime types, not compiler pass)
- [ ] Interpreter module sentinels for: Modbus, DNP3, OpcUa, Watchdog, StateMachine, FailSafe, Redundancy, FirmwareSigner, SecureOta, DeviceIdentity, LightweightCrypto

## MISRA-Equivalent Rule Set for Tallow

The following rules are adapted from MISRA C:2012/2023 for Tallow's type system and safety model:

### Mandatory Rules (always enforced in @safety_critical functions)
| Rule ID | MISRA Equiv | Description |
|---------|-------------|-------------|
| NXM-01 | Dir 4.12 | No dynamic memory allocation (`@no_heap`) |
| NXM-02 | Rule 17.2 | No recursion (`@no_recursion`) |
| NXM-03 | Rule 15.4 | At most one break/continue per loop |
| NXM-04 | Rule 16.4 | Every match must have a default arm (`_`) |
| NXM-05 | Rule 14.2 | All loops must have a reachable termination condition |

### Required Rules (enforced, deviations require @safety_downgrade)
| Rule ID | MISRA Equiv | Description |
|---------|-------------|-------------|
| NXR-01 | Rule 8.13 | Pointer/reference params should be const where possible |
| NXR-02 | Rule 11.3 | No unsafe type casts between unrelated types |
| NXR-03 | Rule 17.7 | Return values from non-void functions must be used |
| NXR-04 | Rule 15.5 | Functions should have a single point of exit |
| NXR-05 | Dir 4.1 | All run-time failures shall be minimized |

### Advisory Rules (warnings in @safety_critical, silent otherwise)
| Rule ID | MISRA Equiv | Description |
|---------|-------------|-------------|
| NXA-01 | Rule 2.2 | No dead code (unreachable statements) |
| NXA-02 | Rule 12.1 | Explicit precedence with parentheses in complex expressions |
| NXA-03 | Rule 15.1 | No goto equivalent (Tallow has no goto, inherently satisfied) |

## ICS Protocol Type Specifications

### Modbus TCP/RTU
- **Function codes:** 01 (Read Coils), 02 (Read Discrete Inputs), 03 (Read Holding Registers), 04 (Read Input Registers), 05 (Write Single Coil), 06 (Write Single Register), 15 (Write Multiple Coils), 16 (Write Multiple Registers)
- **Message structure:** MBAP Header (Transaction ID: u16, Protocol: u16=0, Length: u16, Unit ID: u8) + PDU (Function Code: u8, Data: Bytes)
- **Validation:** Address range 0x0000-0xFFFF, register count 1-125, coil count 1-2000
- **CRC:** CRC-16/Modbus polynomial 0xA001 (RTU mode only)

### DNP3 (IEEE 1815)
- **Layers:** Application (function codes + objects) -> Transport (sequencing) -> Link (framing + CRC)
- **Function codes:** Read (0x01), Write (0x02), Select (0x03), Operate (0x04), Direct Operate (0x05), Confirm (0x00)
- **Objects:** Group/Variation pairs (e.g., Group 30 Var 1 = Analog Input 32-bit)
- **Key feature:** Unsolicited responses (device pushes data without poll)

### OPC-UA (IEC 62541)
- **Node types:** Object, Variable, Method, View, ObjectType, VariableType, ReferenceType, DataType
- **Security:** Application-layer auth (username/password or X.509) + transport-layer encryption (TLS or OPC-UA native)
- **Addressing:** NodeId (numeric, string, GUID, or opaque) + NamespaceIndex
- **Services:** Read, Write, Browse, Subscribe, Call (method invocation)

## Sources

### Primary (HIGH confidence)
- IEC 61508 Wikipedia + Perforce guide -- SIL levels 1-4, software requirements, MC/DC coverage
- ISO 26262 Wikipedia + Embitel guide -- ASIL A-D, decomposition rules, independence requirements
- MISRA C:2023 MathWorks reference -- Dir 4.12 (no dynamic memory), Rule 17.2 (no recursion), full rule categorization
- NIST SP 800-232 (August 2025) -- ASCON-AEAD128, Ascon-Hash256, Ascon-XOF128 finalized standard
- Modbus specification (modbustools.com) -- MBAP header, function codes, register addressing
- OPC Foundation (opcconnect.opcfoundation.org 2025) -- OPC-UA security model, node types, services

### Secondary (MEDIUM confidence)
- Memfault OTA checklist -- A/B bank, anti-rollback, health heartbeat pattern
- Promwad secure OTA guide -- Dual-bank flash, version counter, delta updates
- GitHub locka99/opcua -- Rust OPC-UA implementation reference
- LDRA MISRA C:2025 announcement -- upcoming standard edition

### Tertiary (LOW confidence)
- DNP3 protocol details -- from training data knowledge, verified against ICS-Security-Tools GitHub repo structure
- PHOTON/GIFT lightweight crypto -- secondary algorithms behind ASCON; limited crate ecosystem

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- all needed crates already in workspace (ed25519-dalek, blake3, aes-gcm)
- Architecture: HIGH -- follows established pass patterns (ContractPass, HwSafetyPass, CraPass)
- ICS protocols: MEDIUM -- protocol specs well-documented, but simulated implementation (no real crate deps)
- Pitfalls: HIGH -- identified from prior phase experiences (Phase 23 simulation pattern, Phase 29 crypto simulation)

**Research date:** 2026-03-17
**Valid until:** 2026-04-17 (stable domain -- safety standards change slowly)
