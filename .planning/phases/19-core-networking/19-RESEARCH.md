# Phase 19: Core Networking - Research

**Researched:** 2026-03-06
**Domain:** Networking primitives (QUIC, DNS-over-HTTPS, TLS fingerprinting, WebSockets, packet capture)
**Confidence:** HIGH

## Summary

Phase 19 adds five networking primitives to Tallow's interpreter and stdlib: QuicStream for QUIC/HTTP3, @dns_policy annotation for encrypted DNS, @fingerprint annotation for TLS ClientHello mimicry, WebSocket as a first-class type, and PacketCapture for pcap network capture. All five are implemented as interpreter-level stdlib modules following the established `src/stdlib/net.rs` dispatch pattern, with new struct types (QuicStream, WebSocket, PacketCapture) registered in `src/stdlib/mod.rs` dispatch_method routing.

The existing codebase already has `tokio-tungstenite 0.26` as a dependency (for WebSocket) and `ureq 3` with socks-proxy support (for HTTP). The `net` module currently has only stub `connect`/`listen` functions. New Rust crate dependencies needed: `quinn` + `h3` + `h3-quinn` for QUIC/HTTP3, `hickory-resolver` for DoH, and `pcap` for packet capture. TLS fingerprinting (JA3/JA4) is implemented as a data-driven hash table of known browser fingerprint profiles -- the interpreter simulates the annotation effect by configuring TLS parameters on outgoing connections. The two new annotations (@dns_policy, @fingerprint) extend the existing `Annotation` AST type with no parser changes needed -- just new validation in a lightweight compiler pass or in the interpreter's annotation-aware code paths.

**Primary recommendation:** Implement all five features in `src/stdlib/net.rs` with struct-based types dispatched through the existing stdlib method routing infrastructure. Parser already handles arbitrary annotations -- add semantic validation for the two new annotation names.

**CRITICAL NOTE -- Requirement/Success-Criteria Mismatch:** The success criteria #5 mentions "TorPool routes traffic through Tor" but NET-05 (TorPool) is mapped to Phase 23 per the traceability table. The explicit requirement IDs for this phase are NET-01, NET-02, NET-03, NET-04, NET-09. This research follows the requirement IDs as authoritative. NET-09 is PacketCapture, not TorPool.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| NET-01 | `QuicStream` first-class type with QUIC/HTTP3 support and 0-RTT | quinn 0.11 + h3/h3-quinn crates; QuicStream struct in interpreter; 0-RTT via quinn's `connect_with` with stored session tickets |
| NET-02 | `@dns_policy(.doh)` annotation -- all DNS queries encrypted via DoH | hickory-resolver with `dns-over-https-rustls` feature; annotation parsed by existing parser, validated in interpreter pre-call |
| NET-03 | `@fingerprint(.chrome_120)` -- JA3/JA4 TLS ClientHello fingerprint mimicry | Data-driven fingerprint profile table; wreq/rquest patterns for reference; configure rustls ClientConfig with specific cipher suites and extensions |
| NET-04 | `WebSocket.connect(url)` with typed messages and auto-reconnection | tokio-tungstenite 0.26 already in Cargo.toml; WebSocket struct type with send/recv/close methods |
| NET-09 | `PacketCapture.start(interface)` -- pcap network capture as language primitive | pcap crate (libpcap/Npcap bindings); PacketCapture struct with start/stop/filter/next methods |
</phase_requirements>

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| quinn | 0.11 | QUIC transport | De facto Rust QUIC implementation, async-friendly, pure Rust |
| h3 | 0.0.7 | HTTP/3 protocol | Only maintained HTTP/3 impl for Rust, works with quinn |
| h3-quinn | 0.0.8 | h3 + quinn glue | Official integration layer |
| hickory-resolver | 0.24 | DNS resolver with DoH | Successor to trust-dns, only Rust DNS resolver with DoH support |
| tokio-tungstenite | 0.26 | WebSocket client | ALREADY in Cargo.toml, async WebSocket with TLS |
| pcap | 2.2 | Packet capture | Rust bindings to libpcap/Npcap, mature and maintained |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| rustls | 0.23 | TLS with configurable fingerprint | Already a transitive dep; needed for JA3/JA4 cipher suite control |
| bytes | 1.x | Zero-copy byte buffers | Transitive dep of quinn/h3; used for packet data |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| quinn | quiche (Cloudflare) | quiche is C-based, quinn is pure Rust -- quinn aligns with Tallow's Rust stack |
| hickory-resolver | manual DoH via ureq | hickory handles DNS wire format, caching, retries -- don't hand-roll |
| pcap | pnet (libpnet) | pnet is lower-level raw sockets; pcap provides libpcap API directly, better for capture+filter |

**Installation:**
```bash
cargo add quinn@0.11 h3@0.0.7 h3-quinn@0.0.8 hickory-resolver@0.24 --features hickory-resolver/dns-over-https-rustls pcap@2.2
```

## Architecture Patterns

### Recommended Project Structure
```
src/stdlib/
├── mod.rs           # Add dispatch_method arms for QuicStream, WebSocket, PacketCapture
├── net.rs           # Expand from 2 stubs to full QUIC/WS/DNS/pcap dispatch
└── (no new files)   # Everything stays in net.rs -- single module, consistent with http.rs pattern
```

### Pattern 1: Struct-Based Type Dispatch (established pattern)
**What:** Each networking primitive is a `Value::Struct` with a known name. Methods dispatch through `stdlib::dispatch_method`.
**When to use:** All five features.
**Example:**
```rust
// In src/stdlib/net.rs
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "connect" => Some(quic_connect(args)),      // NET-01
        "ws_connect" => Some(ws_connect(args)),     // NET-04
        "capture_start" => Some(capture_start(args)), // NET-09
        "dns_resolve" => Some(dns_resolve(args)),   // NET-02 (runtime DoH)
        _ => None,
    }
}

pub fn dispatch_method(object: &Value, method: &str, args: Vec<Value>) -> Option<StdlibResult> {
    if let Value::Struct { name, .. } = object {
        match name.as_str() {
            "QuicStream" => Some(quic_method(object, method, args)),
            "WebSocket" => Some(ws_method(object, method, args)),
            "PacketCapture" => Some(capture_method(object, method, args)),
            _ => None,
        }
    } else {
        None
    }
}
```

### Pattern 2: Annotation-Aware Interpreter Dispatch
**What:** @dns_policy and @fingerprint annotations modify how network calls behave within annotated functions.
**When to use:** NET-02 and NET-03.
**Implementation approach:** The interpreter already evaluates annotations on function declarations. Add annotation-aware context that passes DNS/fingerprint config down to stdlib dispatch calls.
```rust
// In interp.rs call_function, before stdlib dispatch:
// Check if current function has @dns_policy or @fingerprint annotations
// If so, thread config into the stdlib dispatch via a thread-local or context parameter
```

### Pattern 3: Global Resource Registry (established pattern from HTTP)
**What:** Active connections/captures stored in `LazyLock<Mutex<HashMap<u64, Resource>>>` statics.
**When to use:** WebSocket connections, PacketCapture sessions, QuicStream connections.
**Example:** See `HTTP_LISTENERS` and `HTTP_STREAMS` in `src/stdlib/http.rs` -- same pattern for networking resources.

### Anti-Patterns to Avoid
- **Don't create separate source files per feature:** Keep all net features in `net.rs` -- the http.rs precedent is ~430 lines for full client+server. Net features will be ~800-1000 lines total.
- **Don't make annotations runtime-only:** @dns_policy and @fingerprint should be validated at parse time (annotation name recognition) even if enforcement is interpreter-level.
- **Don't block on async in stdlib dispatch:** Use `tokio::runtime::Handle::current().block_on()` for async operations in the synchronous stdlib dispatch, matching the pattern used elsewhere in the codebase.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| QUIC protocol | Custom UDP-based QUIC | quinn crate | QUIC has 150+ pages of RFC; connection migration, flow control, loss recovery |
| DNS wire format | Manual DNS packet construction | hickory-resolver | DNS message format, EDNS, DNSSEC, caching, retries |
| WebSocket framing | Manual frame parsing | tokio-tungstenite | Masking, fragmentation, ping/pong, close handshake, compression |
| TLS fingerprint profiles | Manual cipher suite ordering | Data table + rustls config | Browser fingerprints change with each version; maintain as data |
| Packet capture | Raw socket reads | pcap crate (libpcap) | BPF filter compilation, platform-specific capture APIs |

**Key insight:** Every networking protocol has edge cases that take months to discover. Using battle-tested Rust crates for the protocol layer and adding Tallow's type system on top is the right architecture.

## Common Pitfalls

### Pitfall 1: Async/Sync Bridge in Interpreter
**What goes wrong:** quinn and tokio-tungstenite are async. The Tallow interpreter's `call_function` is synchronous.
**Why it happens:** Rust's async is viral -- calling async from sync requires a runtime bridge.
**How to avoid:** Use `tokio::runtime::Handle::current().block_on(future)` since the interpreter already runs inside a tokio runtime (tower-lsp dependency pulls in tokio). If no runtime exists, create one with `tokio::runtime::Runtime::new()`.
**Warning signs:** "Cannot start a runtime from within a runtime" panic.

### Pitfall 2: pcap Requires Elevated Privileges
**What goes wrong:** PacketCapture.start() fails with permission errors on Windows (requires Npcap) and Linux (requires CAP_NET_RAW).
**Why it happens:** Raw packet capture is a privileged operation on all platforms.
**How to avoid:** Return a descriptive `Value::Err` with platform-specific instructions. On Windows, check for Npcap DLL. On Linux, suggest `setcap cap_net_raw+ep` or running as root.
**Warning signs:** "Permission denied" or "No such device" errors.

### Pitfall 3: JA3/JA4 Fingerprint Accuracy
**What goes wrong:** Generated TLS ClientHello doesn't match real browser fingerprints.
**Why it happens:** TLS fingerprinting depends on exact cipher suite ordering, extension ordering, supported groups, and ALPN -- which change per browser version.
**How to avoid:** Use a data-driven approach with verified fingerprint profiles. Don't try to compute JA3 hashes dynamically -- store known-good profiles as (cipher_suites, extensions, groups, alpn) tuples.
**Warning signs:** Anti-bot systems still detecting the connection as non-browser.

### Pitfall 4: WebSocket Reconnection State Loss
**What goes wrong:** Auto-reconnect creates a new connection but loses in-flight messages.
**Why it happens:** WebSocket has no built-in delivery guarantees.
**How to avoid:** Reconnection in the interpreter should re-establish the connection and return the new WebSocket struct. Application-level message replay is the user's responsibility. Document this clearly.
**Warning signs:** Messages silently dropped after reconnect.

### Pitfall 5: QUIC 0-RTT Replay Attacks
**What goes wrong:** 0-RTT data can be replayed by an attacker.
**Why it happens:** 0-RTT sacrifices replay protection for latency.
**How to avoid:** quinn handles this correctly by default (marks 0-RTT data as potentially replayed). Document in the Tallow API that 0-RTT should only be used for idempotent requests.
**Warning signs:** Non-idempotent operations executed twice.

### Pitfall 6: Linking pcap on Windows CI
**What goes wrong:** `pcap` crate fails to build in CI without Npcap SDK.
**Why it happens:** pcap crate requires libpcap headers at build time.
**How to avoid:** Make pcap a conditional dependency behind a `packet-capture` feature flag. Tests that need pcap should be marked `#[ignore]` or gated behind the feature.
**Warning signs:** Build failures in CI with "cannot find -lpcap".

## Code Examples

### QuicStream.connect (NET-01)
```rust
// In src/stdlib/net.rs
fn quic_connect(args: Vec<Value>) -> StdlibResult {
    let url = args.first().map(|v| v.as_string())
        .ok_or("QuicStream.connect requires a URL")?;

    // Parse URL to extract host:port
    let parsed = url::Url::parse(&url).map_err(|e| format!("invalid URL: {e}"))?;
    let host = parsed.host_str().ok_or("URL has no host")?;
    let port = parsed.port().unwrap_or(443);
    let addr = format!("{host}:{port}");

    // Create quinn endpoint and connect
    let rt = tokio::runtime::Handle::current();
    let result = rt.block_on(async {
        let mut endpoint = quinn::Endpoint::client("0.0.0.0:0".parse().unwrap())
            .map_err(|e| format!("QUIC endpoint: {e}"))?;

        let crypto = rustls::ClientConfig::builder()
            .with_root_certificates(/* system roots */)
            .with_no_client_auth();

        let client_config = quinn::ClientConfig::new(Arc::new(
            quinn::crypto::rustls::QuicClientConfig::try_from(crypto).unwrap()
        ));
        endpoint.set_default_client_config(client_config);

        let connection = endpoint.connect(addr.parse().unwrap(), host)
            .map_err(|e| format!("QUIC connect: {e}"))?
            .await
            .map_err(|e| format!("QUIC handshake: {e}"))?;

        Ok::<_, String>(connection)
    })?;

    // Store connection and return QuicStream struct
    let stream_id = store_quic_connection(result);
    Ok(Value::Struct {
        name: "QuicStream".to_string(),
        fields: vec![
            ("url".to_string(), Value::String(url)),
            ("_conn_id".to_string(), Value::Int(stream_id as i128)),
            ("protocol".to_string(), Value::String("QUIC".to_string())),
        ],
    })
}
```

### @dns_policy Annotation Handling (NET-02)
```rust
// The parser already handles @dns_policy(...) as a generic Annotation.
// In the interpreter, when entering a function with @dns_policy:

// Thread-local DNS policy context
thread_local! {
    static DNS_POLICY: RefCell<Option<DnsPolicy>> = RefCell::new(None);
}

enum DnsPolicy {
    Doh,       // DNS-over-HTTPS
    Dot,       // DNS-over-TLS
    Plain,     // Standard DNS (default)
}

// Before executing annotated function body:
fn apply_dns_policy(annotations: &[Annotation]) {
    for ann in annotations {
        if ann.name == "dns_policy" {
            if let Some(arg) = ann.args.first() {
                match arg.value.as_enum_variant() {
                    ".doh" => DNS_POLICY.with(|p| *p.borrow_mut() = Some(DnsPolicy::Doh)),
                    ".dot" => DNS_POLICY.with(|p| *p.borrow_mut() = Some(DnsPolicy::Dot)),
                    _ => {}
                }
            }
        }
    }
}

// In DNS resolution (used by fetch/connect):
fn resolve_dns(hostname: &str) -> Result<Vec<IpAddr>, String> {
    DNS_POLICY.with(|policy| {
        match &*policy.borrow() {
            Some(DnsPolicy::Doh) => resolve_doh(hostname),
            Some(DnsPolicy::Dot) => resolve_dot(hostname),
            _ => resolve_system(hostname),
        }
    })
}
```

### WebSocket.connect (NET-04)
```rust
fn ws_connect(args: Vec<Value>) -> StdlibResult {
    let url = args.first().map(|v| v.as_string())
        .ok_or("WebSocket.connect requires a URL")?;

    let rt = tokio::runtime::Handle::current();
    let result = rt.block_on(async {
        let (ws_stream, _resp) = tokio_tungstenite::connect_async(&url)
            .await
            .map_err(|e| format!("WebSocket connect: {e}"))?;
        Ok::<_, String>(ws_stream)
    })?;

    let ws_id = store_websocket(result);
    Ok(Value::Struct {
        name: "WebSocket".to_string(),
        fields: vec![
            ("url".to_string(), Value::String(url)),
            ("_ws_id".to_string(), Value::Int(ws_id as i128)),
            ("connected".to_string(), Value::Bool(true)),
        ],
    })
}

// Methods: send, recv, close
fn ws_method(object: &Value, method: &str, args: Vec<Value>) -> StdlibResult {
    let ws_id = extract_field_int(object, "_ws_id")? as u64;
    match method {
        "send" => ws_send(ws_id, args),
        "recv" => ws_recv(ws_id),
        "close" => ws_close(ws_id),
        _ => Err(format!("WebSocket has no method '{method}'")),
    }
}
```

### PacketCapture.start (NET-09)
```rust
fn capture_start(args: Vec<Value>) -> StdlibResult {
    let interface = args.first().map(|v| v.as_string())
        .ok_or("PacketCapture.start requires an interface name")?;

    let cap = pcap::Capture::from_device(interface.as_str())
        .map_err(|e| format!("PacketCapture: {e}"))?
        .promisc(true)
        .snaplen(65535)
        .timeout(1000)
        .open()
        .map_err(|e| format!("PacketCapture open: {e}"))?;

    let cap_id = store_capture(cap);
    Ok(Value::Struct {
        name: "PacketCapture".to_string(),
        fields: vec![
            ("interface".to_string(), Value::String(interface)),
            ("_cap_id".to_string(), Value::Int(cap_id as i128)),
            ("active".to_string(), Value::Bool(true)),
        ],
    })
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| trust-dns | hickory-dns | 2024 (renamed) | Use `hickory-resolver`, not `trust-dns-resolver` |
| tungstenite sync | tokio-tungstenite async | Ongoing | Already in Cargo.toml as async version |
| JA3 only | JA3 + JA4 + HTTP/2 fingerprint | 2023-2024 | JA4 is more comprehensive; implement both hash types |
| Manual QUIC | quinn 0.11 (stable API) | 2024 | quinn is production-ready for client use |
| Arti (Tor) experimental | Arti 2.0 released | 2025 | But TorPool is Phase 23, not Phase 19 |

**Deprecated/outdated:**
- `trust-dns-*` crates: renamed to `hickory-*` (RUSTSEC-2025-0017 advisory)
- `ja3` crate alone: JA4 is the modern standard, implement alongside JA3

## Open Questions

1. **pcap feature gating**
   - What we know: pcap requires Npcap on Windows, libpcap on Linux. Build-time dependency.
   - What's unclear: Whether to make it an optional Cargo feature or always include.
   - Recommendation: Make it a default feature that can be disabled. Gate tests behind `#[cfg(feature = "packet-capture")]`.

2. **@fingerprint annotation scope**
   - What we know: Should apply to all outgoing TLS connections within the annotated function.
   - What's unclear: How to thread the fingerprint config through to ureq/quinn TLS setup without changing their internals.
   - Recommendation: Use thread-local context (same as @dns_policy). The interpreter sets the fingerprint profile before entering the function body, clears it on exit.

3. **Async runtime availability**
   - What we know: tokio is a dependency (for tower-lsp). But the interpreter may not always run inside a tokio context.
   - What's unclear: Whether `Handle::current()` will always work.
   - Recommendation: Use `Handle::try_current()` and fall back to creating a new `Runtime` if none exists. This is safe because stdlib dispatch is always synchronous from the interpreter's perspective.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust built-in test + cargo test |
| Config file | Cargo.toml (test profile) |
| Quick run command | `cargo test stdlib::net --lib -- --test-threads=1` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test` |

### Phase Requirements to Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| NET-01 | QuicStream.connect returns typed struct | unit | `cargo test net::tests::quic_stream_type -x` | Wave 0 |
| NET-01 | QUIC 0-RTT flag in struct | unit | `cargo test net::tests::quic_zero_rtt -x` | Wave 0 |
| NET-02 | @dns_policy(.doh) annotation parsed | unit | `cargo test net::tests::dns_policy_annotation -x` | Wave 0 |
| NET-02 | DoH resolver called when policy active | integration | `cargo test net::tests::doh_resolution -x` | Wave 0 |
| NET-03 | @fingerprint(.chrome_120) annotation parsed | unit | `cargo test net::tests::fingerprint_annotation -x` | Wave 0 |
| NET-03 | Fingerprint profile lookup returns cipher suites | unit | `cargo test net::tests::fingerprint_profile_lookup -x` | Wave 0 |
| NET-04 | WebSocket.connect returns typed struct | unit | `cargo test net::tests::ws_connect_type -x` | Wave 0 |
| NET-04 | WebSocket send/recv methods dispatch | unit | `cargo test net::tests::ws_methods -x` | Wave 0 |
| NET-09 | PacketCapture.start returns typed struct | unit | `cargo test net::tests::capture_type -x` | Wave 0 |
| NET-09 | PacketCapture.filter applies BPF | unit | `cargo test net::tests::capture_filter -x` | Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test stdlib::net --lib`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] `src/stdlib/net.rs` -- expand from 2 stubs to full dispatch (tests inline as `mod tests`)
- [ ] Cargo.toml -- add quinn, h3, h3-quinn, hickory-resolver, pcap dependencies
- [ ] `stdlib/net.tl` -- update API stubs with QuicStream, WebSocket, PacketCapture types

## Sources

### Primary (HIGH confidence)
- Existing codebase: `src/stdlib/net.rs`, `src/stdlib/http.rs`, `src/stdlib/mod.rs` -- established dispatch patterns
- Existing codebase: `src/ast.rs` Annotation struct -- parser already handles arbitrary annotations
- Existing codebase: `Cargo.toml` -- tokio-tungstenite 0.26 already present

### Secondary (MEDIUM confidence)
- [quinn crates.io](https://crates.io/crates/quinn) -- quinn 0.11.9, async QUIC transport
- [h3-quinn crates.io](https://crates.io/crates/h3-quinn) -- h3/quinn integration for HTTP/3
- [hickory-dns GitHub](https://github.com/hickory-dns/hickory-dns) -- DNS resolver with DoH support
- [RUSTSEC-2025-0017](https://rustsec.org/advisories/RUSTSEC-2025-0017.html) -- trust-dns renamed to hickory-dns
- [pcap crate GitHub](https://github.com/rust-pcap/pcap) -- Rust libpcap bindings
- [wreq GitHub](https://github.com/0x676e67/wreq) -- TLS fingerprint mimicry patterns (reference for JA3/JA4)
- [tokio-tungstenite](https://crates.io/crates/tokio-tungstenite) -- WebSocket async client

### Tertiary (LOW confidence)
- JA3/JA4 fingerprint accuracy claims -- need real-world validation against anti-bot systems
- Arti Tor client maturity for TorPool -- Phase 23, not this phase, but noted for future reference

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - crate versions verified via crates.io, tokio-tungstenite already in project
- Architecture: HIGH - follows established stdlib dispatch patterns exactly, no new paradigms
- Pitfalls: MEDIUM - async/sync bridge and pcap privilege issues are known but untested in this codebase
- Annotations: HIGH - parser already handles arbitrary @name(...) annotations, just need semantic validation

**Research date:** 2026-03-06
**Valid until:** 2026-04-06 (30 days -- stable ecosystem, quinn/hickory are mature)
