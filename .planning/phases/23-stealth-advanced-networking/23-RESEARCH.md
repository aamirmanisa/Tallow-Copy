# Phase 23: Stealth & Advanced Networking - Research

**Researched:** 2026-03-06
**Domain:** Proxy chaining, WireGuard tunnels, packet capture enhancement, SPIFFE identity, gRPC, traffic shaping, pluggable transports for censorship resistance
**Confidence:** MEDIUM-HIGH

## Summary

Phase 23 adds seven networking capabilities to Tallow's interpreter: TorPool with onion routing (NET-05), ProxyChain multi-hop proxy traversal (NET-06), @identity annotation for SPIFFE-based mTLS zero-trust (NET-07), WireGuard tunnel as a first-class type (NET-08), gRPC client/server with protobuf (NET-10), TrafficShape for traffic analysis resistance (NET-11), and pluggable transports for censorship circumvention (NET-12).

The existing `src/stdlib/net.rs` (1130 lines) already implements QuicStream, WebSocket, PacketCapture, DNS-over-HTTPS, and TLS fingerprinting from Phase 19. It establishes the patterns: `Value::Struct` types with internal `_id` fields, global resource registries (`LazyLock<Mutex<HashMap<u64, T>>>`), and `block_on_async` for async-to-sync bridging. Phase 23 features follow these exact patterns. The `@identity` annotation follows the existing `@opsec`/`@dns_policy`/`@fingerprint` annotation pattern -- parser already handles arbitrary `@name(...)` annotations, validation goes in a compiler pass or interpreter.

Key technology decisions: Arti (Tor Project's official Rust client) is at v1.9.0 with `arti-client` at 0.6.x -- production-ready for circuit creation but API still pre-1.0. BoringTun (Cloudflare) provides userspace WireGuard in Rust. Tonic 0.14.x is the standard Rust gRPC framework. SPIFFE identity uses the `spiffe` crate (0.11.x). Pluggable transports use the `ptrs` crate (Rust implementation of obfs4/o5). For traffic shaping, no established Rust crate exists -- this is implemented as interpreter-level padding/timing logic.

**Primary recommendation:** Implement all features in `src/stdlib/net.rs` following the established struct-type + global-registry pattern. Split into 3 plans: (1) TorPool + ProxyChain + WireGuard tunnel types, (2) @identity annotation + gRPC client/server, (3) TrafficShape + pluggable transports.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| NET-05 | `TorPool` type with onion-routed circuits and `OnionAddr` for hidden services | arti-client 0.6.x for Tor circuit management; TorPool struct with circuit rotation; OnionAddr type for .onion addresses |
| NET-06 | `ProxyChain([socks5, http, tor])` multi-hop proxy chaining with per-hop rotation | ureq socks-proxy already in deps; chain SOCKS5/HTTP/Tor hops sequentially; ProxyChain struct with ordered hop list |
| NET-07 | `@identity` annotation for mTLS/zero-trust with SPIFFE identity | spiffe crate 0.11.x for SPIFFE ID parsing/validation; annotation validated in compiler pass; thread-local identity context |
| NET-08 | `Tunnel.wireguard(endpoint, key)` first-class WireGuard VPN tunnels | boringtun crate for userspace WireGuard; Tunnel struct with endpoint/key/handshake state |
| NET-10 | gRPC client/server with protobuf code generation | tonic 0.14.x + prost for protobuf; GrpcServer/GrpcClient struct types; service definition via Tallow structs |
| NET-11 | `TrafficShape` for padding, constant-rate transmission, cover traffic | Custom implementation -- no Rust crate; interpreter-level timing control with configurable padding/rate |
| NET-12 | `Transport.obfs4()` / `.meek()` / `.snowflake()` pluggable transports | ptrs crate for obfs4 in Rust; snowflake/meek via subprocess or simplified WebRTC/HTTPS tunnel |
</phase_requirements>

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| arti-client | 0.6.x | Tor circuit creation and management | Official Tor Project Rust implementation; production-deployed; only Rust Tor client |
| boringtun | 0.6.x | Userspace WireGuard protocol | Cloudflare-maintained; deployed on millions of devices; pure Rust |
| tonic | 0.14.x | gRPC client/server framework | De facto Rust gRPC; async, high-performance; used by major projects |
| prost | 0.13.x | Protobuf serialization/deserialization | Standard Rust protobuf; used by tonic for codegen |
| spiffe | 0.11.x | SPIFFE identity parsing and validation | Official Rust SPIFFE crate; SpiffeId, TrustDomain, SVID support |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| tonic-build | 0.14.x | Protobuf codegen at build time | gRPC service definition compilation |
| ptrs | 0.x | obfs4 pluggable transport in Rust | Censorship resistance (NET-12) |
| tokio (existing) | 1.x | Async runtime | Already in Cargo.toml; needed for arti, tonic, boringtun async ops |
| rustls (existing) | 0.23 | TLS for SPIFFE mTLS | Already in Cargo.toml; spiffe-rustls integration |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| arti-client | Spawn tor binary as subprocess | arti is embeddable library; subprocess is simpler but less control |
| boringtun | kernel WireGuard module | Userspace is portable (no root needed for tunnel logic); kernel is faster but platform-specific |
| tonic | grpc crate (CNCF successor) | grpc crate is not yet stable; tonic 0.14.x is production-ready now |
| ptrs | Go ptx reference implementations | Rust-native avoids CGo; ptrs implements obfs4 in pure Rust |

**Installation:**
```bash
cargo add arti-client@0.6 boringtun@0.6 tonic@0.14 prost@0.13 spiffe@0.11
cargo add --build tonic-build@0.14
```

## Architecture Patterns

### Recommended Project Structure
```
src/stdlib/
    net.rs           # Expand with TorPool, ProxyChain, Tunnel, GrpcServer/Client,
                     # TrafficShape, Transport types (~2000 lines total after phase 23)
src/
    identity_pass.rs # NEW: @identity annotation validation pass (E10xx error codes)
stdlib/
    net.tl           # Update API stubs with new types
```

### Pattern 1: Struct-Based Type + Global Registry (established)
**What:** Each new networking primitive is a `Value::Struct` stored in a `LazyLock<Mutex<HashMap<u64, T>>>` global.
**When to use:** TorPool, ProxyChain, Tunnel, GrpcServer, GrpcClient, TrafficShape, Transport.
**Example:**
```rust
// TorPool registry
struct TorConnection {
    client: arti_client::TorClient<tor_rtcompat::PreferredRuntime>,
}

static TOR_CONNECTIONS: LazyLock<Mutex<HashMap<u64, TorConnection>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn tor_pool_create(args: Vec<Value>) -> StdlibResult {
    let size = /* extract size arg */ 3;
    let id = next_net_id();

    let result = block_on_async(async move {
        let config = arti_client::TorClientConfig::default();
        let client = arti_client::TorClient::create_bootstrapped(config).await
            .map_err(|e| format!("Tor bootstrap: {e}"))?;
        Ok::<_, String>(client)
    });

    match result {
        Ok(client) => {
            let mut conns = TOR_CONNECTIONS.lock().unwrap();
            conns.insert(id, TorConnection { client });
            Ok(Value::Struct {
                name: "TorPool".to_string(),
                fields: vec![
                    ("size".to_string(), Value::Int(size as i128)),
                    ("_tor_id".to_string(), Value::Int(id as i128)),
                    ("circuit_count".to_string(), Value::Int(0)),
                ],
            })
        }
        Err(e) => Ok(Value::Err(Box::new(Value::String(format!("TorPool: {e}"))))),
    }
}
```

### Pattern 2: Annotation Compiler Pass (established by @opsec, @dns_policy, @fingerprint)
**What:** `@identity` annotation is collected and validated in a dedicated compiler pass.
**When to use:** NET-07 -- @identity annotation for SPIFFE mTLS.
**Implementation:** Create `src/identity_pass.rs` following `src/opsec_pass.rs` pattern:
- Phase 1: Collect all `@identity` annotations from function declarations
- Phase 2: Validate SPIFFE ID format (`spiffe://trust-domain/path`)
- Phase 3: Ensure annotated functions that make network calls use the identity context
- Error codes: E10xx range (next available after E09xx for opsec)

```rust
// In identity_pass.rs
pub struct IdentityPass<'a> {
    program: &'a Program,
    env: &'a TypeEnv,
    pub diags: Diagnostics,
    identity_map: HashMap<String, String>, // fn_name -> spiffe_id
}

// Validation: @identity("spiffe://example.org/service")
// - Must be valid SPIFFE ID format
// - Thread-local context set before function body execution
// - Connections within annotated function use mTLS with this identity
```

### Pattern 3: ProxyChain as Ordered Hop List
**What:** ProxyChain takes an array of proxy specs and routes traffic through each hop sequentially.
**When to use:** NET-06 multi-hop proxy chaining.
**Design:**
```rust
// Each hop is a ProxyHop struct
// ProxyChain stores ordered Vec<ProxyHop> and routes fetch() calls through them
struct ProxyHop {
    hop_type: String,   // "socks5", "http", "tor"
    address: String,    // "socks5://host:port" or "tor" for Arti
}

// In interpreter: when a fetch() is called within a ProxyChain context,
// the chain configures ureq's proxy settings per-hop
// SOCKS5 proxying is already supported: ureq has socks-proxy feature
```

### Pattern 4: Simplified gRPC (interpreter-level, no codegen)
**What:** gRPC in the interpreter doesn't need full protobuf codegen. Use tonic's runtime API with dynamic messages.
**When to use:** NET-10.
**Design:** GrpcServer defines services as Tallow closures. GrpcClient calls services by name with Value arguments serialized to protobuf-like format (JSON wire format as intermediate).

### Anti-Patterns to Avoid
- **Don't compile .proto files at Tallow compile time:** The interpreter doesn't have a codegen step. Use dynamic message serialization (JSON-based wire format over gRPC) or simple tonic server with generic handlers.
- **Don't embed a full Tor relay:** arti-client is a CLIENT. It creates circuits through the Tor network, it doesn't run a relay.
- **Don't require root/admin for WireGuard:** boringtun is userspace. The tunnel struct manages crypto + packet transforms; actual tun device creation may need privileges, but the protocol logic doesn't.
- **Don't build traffic shaping as a separate async task per connection:** Use a simple rate-limiter + padding injector in the fetch/send path.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Tor circuit creation | Custom onion routing | arti-client | Tor protocol has 7+ RFCs; circuit negotiation, directory authority, relay selection |
| WireGuard handshake | Custom Noise_IK + ChaCha20 | boringtun | WireGuard handshake has precise timing, cookie, and DoS protection requirements |
| gRPC framing | Custom HTTP/2 + protobuf | tonic | gRPC frame encoding, flow control, metadata, deadline propagation |
| SPIFFE ID validation | Regex-based validation | spiffe crate | SPIFFE IDs have specific trust domain rules, path validation, URI encoding |
| obfs4 protocol | Custom byte randomization | ptrs crate | obfs4 uses ntor handshake, Elligator2 encoding, active probing resistance |
| SOCKS5 chaining | Manual socket forwarding | ureq socks-proxy + sequential connection | SOCKS5 AUTH, DNS resolution, IPv6, error handling |

**Key insight:** Every protocol in this phase has adversarial threat models (censors, traffic analysts, MitM). Using battle-tested implementations is not optional -- subtle bugs become security vulnerabilities.

## Common Pitfalls

### Pitfall 1: Arti Bootstrap Time
**What goes wrong:** `TorClient::create_bootstrapped()` takes 5-30 seconds to download consensus and establish circuits.
**Why it happens:** Tor needs to fetch directory information and build guard/middle/exit circuits.
**How to avoid:** Bootstrap asynchronously. TorPool.create() should return immediately with a "bootstrapping" status. Provide TorPool.wait_ready() or auto-bootstrap on first use with a timeout.
**Warning signs:** Test timeouts; user confusion about "why is this so slow."

### Pitfall 2: WireGuard Requires TUN Device
**What goes wrong:** boringtun provides the crypto/protocol layer but doesn't create the actual tunnel interface.
**Why it happens:** TUN/TAP device creation requires OS-specific privileged operations.
**How to avoid:** For the interpreter, implement Tunnel.wireguard() as a WireGuard protocol handler that encrypts/decrypts packets. Actual tunnel device creation is out of scope -- the interpreter models the protocol, not the OS interface. Document that codegen will handle full tunnel creation.
**Warning signs:** "Permission denied" creating tun0; tests failing on CI without admin.

### Pitfall 3: ProxyChain Order Matters
**What goes wrong:** Proxy chain `[socks5, tor, http]` routes differently than `[tor, socks5, http]`.
**Why it happens:** Each hop sees traffic from the previous hop. The exit node (last hop) sees the destination.
**How to avoid:** Document clearly: first hop = entry point, last hop = exit point. The chain builds from inner-to-outer: connect to hop[0], through hop[0] connect to hop[1], etc.
**Warning signs:** Traffic appearing to originate from wrong IP.

### Pitfall 4: gRPC Without Protobuf Codegen
**What goes wrong:** Standard gRPC requires .proto files compiled by protoc into Rust code.
**Why it happens:** The Tallow interpreter doesn't have a build step for protobuf codegen.
**How to avoid:** Implement gRPC with dynamic services using tonic's generic service handler. Client sends JSON-serialized messages; server deserializes to Value. This is "gRPC-like" but works without protoc. Alternatively, use a simplified approach: gRPC service definitions in Tallow syntax, serialized as length-prefixed JSON over HTTP/2.
**Warning signs:** Requiring protoc installation; complex build.rs changes.

### Pitfall 5: Traffic Shaping Timing Precision
**What goes wrong:** Constant-rate transmission has timing jitter due to OS scheduling.
**Why it happens:** `tokio::time::interval` is not perfectly precise; OS may delay tasks.
**How to avoid:** Accept ~1ms jitter as sufficient for traffic analysis resistance. The goal is to defeat statistical analysis, not achieve hardware-level precision. Use tokio intervals with `MissedTickBehavior::Delay`.
**Warning signs:** Variable padding intervals in tests.

### Pitfall 6: Pluggable Transport Binary Dependencies
**What goes wrong:** Snowflake requires WebRTC stack; meek requires domain-fronting CDN infrastructure.
**Why it happens:** These transports have external infrastructure dependencies beyond just code.
**How to avoid:** Implement obfs4 natively (ptrs crate). For snowflake/meek, provide simplified client stubs that connect to existing Tor Project infrastructure (snowflake broker, meek reflector). Don't try to run full snowflake/meek servers.
**Warning signs:** Complex WebRTC dependency tree; CDN configuration requirements.

## Code Examples

### TorPool Creation (NET-05)
```rust
// In src/stdlib/net.rs
fn tor_pool_create(args: Vec<Value>) -> StdlibResult {
    let size = match args.first() {
        Some(Value::Int(n)) => *n as u32,
        _ => 3, // default 3 circuits
    };

    let id = next_net_id();

    // Bootstrap Tor client (async, may take seconds)
    let result = block_on_async(async move {
        let config = arti_client::TorClientConfig::default();
        let client = arti_client::TorClient::create_bootstrapped(config).await
            .map_err(|e| format!("Tor bootstrap failed: {e}"))?;
        Ok::<_, String>(client)
    });

    match result {
        Ok(client) => {
            // Store in registry
            let mut conns = TOR_CONNECTIONS.lock().unwrap();
            conns.insert(id, TorConnection { client });

            Ok(Value::Struct {
                name: "TorPool".to_string(),
                fields: vec![
                    ("size".to_string(), Value::Int(size as i128)),
                    ("_tor_id".to_string(), Value::Int(id as i128)),
                    ("ready".to_string(), Value::Bool(true)),
                ],
            })
        }
        Err(e) => Ok(Value::Err(Box::new(Value::String(e)))),
    }
}

// TorPool.fetch(url) -- route through Tor
fn tor_fetch(tor_id: u64, args: Vec<Value>) -> StdlibResult {
    let url = args.first().map(|v| v.as_string())
        .ok_or("TorPool.fetch requires a URL")?;

    let client = {
        let conns = TOR_CONNECTIONS.lock().unwrap();
        conns.get(&tor_id)
            .ok_or(format!("TorPool {tor_id} not found"))?
            .client.clone()
    };

    let url_clone = url.clone();
    let result = block_on_async(async move {
        let mut stream = client.connect((&url_clone as &str, 443)).await
            .map_err(|e| format!("Tor connect: {e}"))?;
        // ... HTTP over Tor stream
        Ok::<String, String>("response body".into())
    });

    match result {
        Ok(body) => Ok(Value::String(body)),
        Err(e) => Ok(Value::Err(Box::new(Value::String(e)))),
    }
}
```

### ProxyChain Construction (NET-06)
```rust
fn proxy_chain_create(args: Vec<Value>) -> StdlibResult {
    // args[0] should be an array of proxy specs
    let hops = match args.first() {
        Some(Value::Array(arr)) => arr.iter().map(|v| v.as_string()).collect::<Vec<_>>(),
        _ => return Err("ProxyChain requires an array of proxy specs".into()),
    };

    let id = next_net_id();

    // Validate each hop
    let parsed_hops: Vec<(String, String)> = hops.iter().map(|h| {
        if h.starts_with("socks5://") { ("socks5".into(), h.clone()) }
        else if h.starts_with("http://") || h.starts_with("https://") { ("http".into(), h.clone()) }
        else if h == "tor" { ("tor".into(), "tor".into()) }
        else { ("unknown".into(), h.clone()) }
    }).collect();

    let hop_values: Vec<Value> = parsed_hops.iter().map(|(t, a)| {
        Value::Struct {
            name: "ProxyHop".to_string(),
            fields: vec![
                ("type".to_string(), Value::String(t.clone())),
                ("address".to_string(), Value::String(a.clone())),
            ],
        }
    }).collect();

    Ok(Value::Struct {
        name: "ProxyChain".to_string(),
        fields: vec![
            ("_chain_id".to_string(), Value::Int(id as i128)),
            ("hops".to_string(), Value::Array(hop_values)),
            ("hop_count".to_string(), Value::Int(parsed_hops.len() as i128)),
        ],
    })
}
```

### @identity Annotation Handling (NET-07)
```rust
// In identity_pass.rs -- follows opsec_pass.rs pattern

fn collect_identity_annotation(&mut self, f: &FnDecl) {
    for ann in &f.annotations {
        if ann.name == "identity" {
            // First positional arg or named "spiffe" arg
            let spiffe_id = ann.args.first()
                .map(|a| match &a.value.kind {
                    ExprKind::StringLit(s) => s.clone(),
                    _ => String::new(),
                })
                .unwrap_or_default();

            if !spiffe_id.starts_with("spiffe://") {
                self.diags.error(
                    ann.span.clone(),
                    "E1000",
                    format!("@identity requires a valid SPIFFE ID (spiffe://trust-domain/path), got '{spiffe_id}'"),
                );
            } else {
                self.identity_map.insert(f.name.clone(), spiffe_id);
            }
        }
    }
}

// In interpreter: thread-local identity context (like dns_policy/fingerprint)
thread_local! {
    pub static SPIFFE_IDENTITY: RefCell<Option<String>> = RefCell::new(None);
}
```

### TrafficShape Type (NET-11)
```rust
fn traffic_shape_create(args: Vec<Value>) -> StdlibResult {
    let id = next_net_id();

    // Extract configuration from args
    let padding_size = extract_named_int(&args, "padding").unwrap_or(0);
    let rate_ms = extract_named_int(&args, "rate_ms").unwrap_or(100);
    let cover = extract_named_bool(&args, "cover_traffic").unwrap_or(false);

    Ok(Value::Struct {
        name: "TrafficShape".to_string(),
        fields: vec![
            ("_shape_id".to_string(), Value::Int(id as i128)),
            ("padding".to_string(), Value::Int(padding_size as i128)),
            ("rate_ms".to_string(), Value::Int(rate_ms as i128)),
            ("cover_traffic".to_string(), Value::Bool(cover)),
            ("active".to_string(), Value::Bool(false)),
        ],
    })
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| C tor binary + SOCKS5 | arti-client embedded Rust | 2025 (Arti 1.0) | Can embed Tor directly in Tallow interpreter; no subprocess |
| Linux kernel WireGuard | boringtun userspace | 2019+ (stable) | Cross-platform WireGuard without kernel module |
| tonic as only Rust gRPC | Official grpc crate being developed | 2025 (announced) | Use tonic 0.14.x now; monitor grpc crate for future |
| obfs4 in Go (lyrebird) | ptrs crate in Rust | 2024+ | Native Rust obfs4; no CGo dependency |
| Manual SPIFFE ID parsing | spiffe crate 0.11 | 2024+ | Proper trust domain validation, SVID handling |

**Deprecated/outdated:**
- `torut` crate: Unmaintained; use `arti-client` instead
- `wireguard-rs`: Abandoned; use `boringtun` (Cloudflare/Firezone maintained)
- Manual gRPC over HTTP/2: Use tonic; it handles framing, flow control, metadata

## Open Questions

1. **Arti dependency weight**
   - What we know: arti-client pulls in a significant dependency tree (tor-proto, tor-netdir, etc.)
   - What's unclear: Exact impact on binary size and compile time
   - Recommendation: Make arti-client an optional dependency behind a `tor` feature flag (like `packet-capture`). TorPool returns a descriptive error if feature is disabled.

2. **gRPC without protoc**
   - What we know: Standard gRPC requires .proto compilation. Tallow interpreter has no build step.
   - What's unclear: Whether tonic's dynamic/generic service API is sufficient without codegen.
   - Recommendation: Implement a simplified gRPC-like server using tonic's lower-level `tower::Service` API with JSON wire format. Full protobuf codegen is a codegen-phase (Phase 16+) concern.

3. **Snowflake/meek implementation depth**
   - What we know: Snowflake needs WebRTC; meek needs domain-fronting CDN.
   - What's unclear: Whether to implement full protocol or just client stubs connecting to existing infrastructure.
   - Recommendation: Implement obfs4 natively via ptrs. For snowflake/meek, provide client stubs that use Tor Project's existing broker/reflector infrastructure. Full standalone implementations are out of scope.

4. **boringtun integration depth**
   - What we know: boringtun provides the WireGuard protocol (handshake, encryption). TUN device creation is OS-specific.
   - What's unclear: Whether to create actual OS tunnel interfaces or just model the protocol.
   - Recommendation: Model the WireGuard protocol in the interpreter (handshake, encrypt/decrypt). Actual TUN device creation requires elevated privileges and is a codegen/runtime concern. The interpreter proves the API design.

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
| NET-05 | TorPool.create returns typed struct | unit | `cargo test net::tests::tor_pool_type` | Wave 0 |
| NET-05 | OnionAddr type construction | unit | `cargo test net::tests::onion_addr_type` | Wave 0 |
| NET-06 | ProxyChain construction with hop array | unit | `cargo test net::tests::proxy_chain_create` | Wave 0 |
| NET-06 | ProxyChain per-hop rotation | unit | `cargo test net::tests::proxy_chain_rotation` | Wave 0 |
| NET-07 | @identity annotation parsed | unit | `cargo test identity_pass::tests::identity_annotation` | Wave 0 |
| NET-07 | Invalid SPIFFE ID rejected | unit | `cargo test identity_pass::tests::invalid_spiffe` | Wave 0 |
| NET-08 | Tunnel.wireguard returns typed struct | unit | `cargo test net::tests::wireguard_tunnel_type` | Wave 0 |
| NET-10 | GrpcServer type construction | unit | `cargo test net::tests::grpc_server_type` | Wave 0 |
| NET-10 | GrpcClient type construction | unit | `cargo test net::tests::grpc_client_type` | Wave 0 |
| NET-11 | TrafficShape configuration | unit | `cargo test net::tests::traffic_shape_config` | Wave 0 |
| NET-11 | TrafficShape padding calculation | unit | `cargo test net::tests::traffic_shape_padding` | Wave 0 |
| NET-12 | Transport.obfs4() returns typed struct | unit | `cargo test net::tests::transport_obfs4_type` | Wave 0 |
| NET-12 | Transport.meek() returns typed struct | unit | `cargo test net::tests::transport_meek_type` | Wave 0 |
| NET-12 | Transport.snowflake() returns typed struct | unit | `cargo test net::tests::transport_snowflake_type` | Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test stdlib::net --lib`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] `src/stdlib/net.rs` -- expand with TorPool, ProxyChain, Tunnel, Grpc*, TrafficShape, Transport types
- [ ] `src/identity_pass.rs` -- new file: @identity annotation validation (E10xx errors)
- [ ] `src/lib.rs` -- add `pub mod identity_pass;`
- [ ] `src/main.rs` -- wire IdentityPass into check/build/run pipelines
- [ ] `src/stdlib/mod.rs` -- add dispatch_method arms for new struct types
- [ ] `stdlib/net.tl` -- update API stubs with all new types
- [ ] `Cargo.toml` -- add optional dependencies (arti-client, boringtun, tonic, prost, spiffe, ptrs)
- [ ] Feature flags: `tor`, `wireguard`, `grpc`, `pluggable-transports` -- all optional

## Sources

### Primary (HIGH confidence)
- Existing codebase: `src/stdlib/net.rs` -- 1130 lines of established patterns (QuicStream, WebSocket, PacketCapture)
- Existing codebase: `src/opsec_pass.rs` -- annotation validation pass pattern for @identity
- Existing codebase: `src/ast.rs` Annotation struct -- parser handles arbitrary annotations
- Existing codebase: `src/stdlib/mod.rs` -- dispatch_method routing for struct types

### Secondary (MEDIUM confidence)
- [Arti 1.0 release blog](https://blog.torproject.org/arti_100_released/) -- Tor Project official, Arti is production-ready
- [arti-client on crates.io](https://crates.io/crates/arti-client) -- v0.6.x API, async TorClient
- [boringtun on GitHub](https://github.com/cloudflare/boringtun) -- Cloudflare userspace WireGuard
- [tonic on crates.io](https://crates.io/crates/tonic) -- v0.14.3, gRPC framework
- [spiffe on crates.io](https://crates.io/crates/spiffe) -- v0.11.3, SPIFFE identity
- [ptrs on GitHub](https://github.com/jmwample/ptrs) -- Rust obfs4/o5 pluggable transports
- [rust-spiffe on GitHub](https://github.com/maxlambrecht/rust-spiffe) -- SPIFFE + rustls integration

### Tertiary (LOW confidence)
- Traffic shaping implementation details -- no established Rust crate; custom implementation needed
- Snowflake/meek full client implementation -- complex external dependencies; simplified stubs recommended
- gRPC without protoc -- tonic's dynamic service API not well-documented for this use case

## Metadata

**Confidence breakdown:**
- Standard stack: MEDIUM-HIGH -- arti-client and boringtun are established but large dependencies; tonic is well-known
- Architecture: HIGH -- follows exact patterns from Phase 19 (struct types, global registries, block_on_async)
- Pitfalls: MEDIUM -- Arti bootstrap timing and WireGuard privilege issues are known but untested in this codebase
- @identity annotation: HIGH -- directly mirrors @opsec pattern already implemented
- TrafficShape: LOW -- custom implementation with no reference crate; design is speculative
- Pluggable transports: MEDIUM -- ptrs exists for obfs4 but snowflake/meek require simplified approach

**Research date:** 2026-03-06
**Valid until:** 2026-04-06 (30 days -- arti/tonic are relatively stable; check for point releases)
