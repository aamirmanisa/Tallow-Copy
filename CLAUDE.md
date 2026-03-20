# TALLOW Programming Language — Complete Design Documentation
> Export for Claude Code  
> Version: 0.1-design  
> Status: Pre-compiler, syntax + architecture locked

---

## TABLE OF CONTENTS

1. [Identity & Vision](#1-identity--vision)
2. [Competitive Landscape](#2-competitive-landscape)
3. [Core Architecture — Five Pillars](#3-core-architecture--five-pillars)
4. [Syntax Design](#4-syntax-design)
5. [Type System](#5-type-system)
6. [The @legal Annotation System](#6-the-legal-annotation-system)
7. [Cryptography Primitives](#7-cryptography-primitives)
8. [Networking & IPPool](#8-networking--ippool)
9. [Agent Task System](#9-agent-task-system)
10. [Error Handling](#10-error-handling)
11. [Standard Library Structure](#11-standard-library-structure)
12. [Compiler Architecture](#12-compiler-architecture)
13. [Build Toolchain](#13-build-toolchain)
14. [Roadmap](#14-roadmap)
15. [Full Code Examples](#15-full-code-examples)

---

## 1. IDENTITY & VISION

### Name
**TALLOW** (pronounced /nɪks/ — rhymes with "fix")

### Etymology
- *Tallow* (German): a water nymph that appears, then vanishes — perfect privacy metaphor
- *To nix*: to cancel, erase, void — zero data retention
- The river Styx: what crosses over doesn't come back

### Tagline
> *privacy-first systems language*

### File Extension
`.tl`

### CLI
```bash
tallow build main.tl
tallow run scraper.tl
tallow audit              # generates legal compliance report
tallow version            # 0.1.0
```

### Core Philosophy
> **Illegal operations don't compile. Legal ones are fast by default.**

### The One Sentence Pitch
*Tallow is a systems programming language where privacy, legal compliance, and post-quantum cryptography are enforced at compile time — not bolted on after.*

### Why Tallow Exists
Every existing language treats privacy as a library problem. Developers:
- Import `crypto` and hope they use it right
- Add GDPR compliance as a post-launch checklist
- Implement IP rotation via fragile third-party proxies
- Migrate to post-quantum crypto only when forced

Tallow makes all of this **wrong by default impossible**.

---

## 2. COMPETITIVE LANDSCAPE

### What Every Competitor Does vs. Tallow

| Feature | Rust | Mojo | Go | Carbon | Jule | **Tallow** |
|---------|------|------|-----|--------|------|----------|
| Memory safety | ✅ | ✅ | Partial | ✅ | ✅ | ✅ |
| Systems performance | ✅ | ✅ | Partial | ✅ | ✅ | ✅ |
| PQC crypto default | ❌ | ❌ | ❌ | ❌ | ❌ | **✅** |
| Legal compliance in compiler | ❌ | ❌ | ❌ | ❌ | ❌ | **✅** |
| Built-in IP rotation at scale | ❌ | ❌ | ❌ | ❌ | ❌ | **✅** |
| Agent-task boundaries | ❌ | ❌ | ❌ | ❌ | ❌ | **✅** |
| GDPR/CCPA audit trail | ❌ | ❌ | ❌ | ❌ | ❌ | **✅** |

### Key Market Facts
- GDPR fines in 2025: €2.3 billion (+38% YoY)
- Privacy-enhancing tech market: $3-4.4B (2024) → $28B (2030)
- NIST PQC deadline: RSA/ECC deprecated by 2030, disallowed by 2035
- AI agent market: $7.6B (2025) → $52B (2030)
- Web scraping compliance described as "minefield" — every data point has legal strings

### Competitor Status (March 2026)
- **Google Carbon**: Still experimental, MVP not shipped, C++ migration tool only
- **Mojo**: $380M raised, AI kernel focus — different layer entirely
- **Jule**: Beta, memory safety only, no privacy features
- **Hylo**: Academic experiment, years from v1.0
- **Microsoft**: Adopting Rust, not building languages

**The field is clear.**

---

## 3. CORE ARCHITECTURE — FIVE PILLARS

### Pillar 1: Extreme Performance
- Target: microsecond HTTP requests, <1ms script startup
- io_uring backend (Linux 5.1+) for async I/O
- DPDK option for kernel bypass (10M+ connections)
- SIMD string processing (32 bytes at once)
- Arena allocators, zero GC
- Comptime execution (work done at compile time, zero runtime cost)

**Speed targets vs Python + uv:**

| Operation | Python + uv | Tallow Target | Method |
|-----------|------------|-------------|--------|
| Script startup | 80ms | <1ms | Native binary, no interpreter |
| HTTP fetch (1 req) | ~2ms | ~50µs | io_uring |
| Parse 10K HTML pages | ~8s | ~40ms | SIMD tokenizer |
| Encrypt 1GB | ~12s | ~200ms | AES-NI hardware |
| 100K concurrent reqs | ❌ | ✅ | io_uring + userspace TCP |

### Pillar 2: Privacy by Default
- `private` and `secret` type qualifiers — compiler-tracked
- Private types cannot be logged, sent unencrypted, or stored without retention
- Secret types: zero-wiped from memory on scope exit, never appear in errors
- `.redact()` method on all private types

### Pillar 3: Legal Compliance in Compiler
- `@legal` annotation required on all network-touching functions
- Compiler generates audit logs automatically
- Legal basis maps directly to GDPR Art.6:
  - `.public_data` — hiQ v. LinkedIn precedent
  - `.consent` — explicit user consent
  - `.legitimate_interest` — requires `lia_completed: true`
  - `.research` — academic/journalistic protection
  - `.contract` — contractual necessity
  - `.vital_interests` — emergency situations
- Jurisdiction-aware: auto-detects and applies relevant law
- `tallow audit` generates court-ready compliance documentation

### Pillar 4: Post-Quantum Cryptography Default
- ML-KEM-768 for key exchange (NIST PQC standard)
- ML-DSA for signatures
- Argon2id for password hashing
- All classical algorithms available but not default
- Hybrid mode (classical + PQC) available for transition period
- Zero migration cost — new code is PQC-compliant on day 1

### Pillar 5: Unlimited IP Connections
- `IPPool` is a first-class language primitive
- Scales from 10K (epoll) → 1M (io_uring) → 10M+ (DPDK)
- Distributed mode: multiple nodes appear as single pool
- Auto-tunes kernel parameters at runtime (restored on exit)
- Per-request IP rotation built in

---

## 4. SYNTAX DESIGN

### Variables and Mutability
```nx
// Immutable by default
let name = "tallow"           // String, immutable
var count = 0               // Int, mutable

// Explicit types
let port: u16 = 8080
let rate: f64 = 2.5
let big:  i64 = 100_000_000   // underscore separators

// Constants
const VERSION = "0.1.0"
const MAX_CONNECTIONS: u32 = 100_000
```

### Functions
```nx
// Basic function
fn add(a: i32, b: i32) -> i32 {
    a + b                   // implicit return, no semicolon
}

// Multiple return
fn parse(raw: Bytes) -> (Data, Error?) {
    ...
}

// Usage
let (data, err) = parse(raw)
if err != nil { bail err }

// Closures
let double = { x: i32 -> x * 2 }
let result = double(5)      // 10

// Higher-order
fn apply(f: fn(i32) -> i32, x: i32) -> i32 {
    f(x)
}
```

### Control Flow
```nx
// if/else
if count > 10 {
    print("big")
} else if count > 5 {
    print("medium")
} else {
    print("small")
}

// match (exhaustive, no fallthrough)
match status {
    200 -> print("ok")
    404 -> print("not found")
    500 -> print("error")
    _   -> print("unknown: {status}")
}

// match on Result
let result = divide(10.0, 2.0) match {
    Ok(val)  -> val
    Err(msg) -> { print("error: {msg}"); 0.0 }
}

// loops
for item in items {
    print(item)
}

for i in 0..100 {
    print(i)
}

while condition {
    ...
}
```

### String Interpolation
```nx
let name = "world"
let msg = "hello {name}"           // "hello world"
let url = "https://{domain}/api"
let log = "fetched {results.len} items in {elapsed}ms"
```

### Structs
```nx
struct Config {
    host:     String,
    port:     u16,
    timeout:  Duration,
    max_conn: u32 = 1000    // default value
}

// Instantiation
let cfg = Config {
    host:    "localhost",
    port:    8080,
    timeout: 30.seconds
}

// Methods
impl Config {
    fn url(self) -> String {
        "http://{self.host}:{self.port}"
    }

    fn with_port(self, port: u16) -> Config {
        Config { ...self, port: port }
    }
}
```

### Enums
```nx
enum Status {
    Active,
    Inactive,
    Pending(reason: String)
}

let s = Status.Pending(reason: "awaiting review")

match s {
    Active          -> print("active")
    Inactive        -> print("inactive")
    Pending(reason) -> print("pending: {reason}")
}
```

### Generics
```nx
fn first<T>(items: []T) -> T? {
    if items.len == 0 { return nil }
    items[0]
}

struct Cache<K, V> {
    data: Map<K, V>
    fn get(self, key: K) -> V?  { self.data[key] }
    fn set(self, key: K, val: V) { self.data[key] = val }
}
```

---

## 5. TYPE SYSTEM

### Primitive Types
```nx
// Integers
i8, i16, i32, i64, i128    // signed
u8, u16, u32, u64, u128    // unsigned
isize, usize               // platform-sized

// Floats
f32, f64

// Other
bool                       // true / false
char                       // Unicode scalar
String                     // UTF-8 heap string
Bytes                      // []u8
```

### Privacy Type Qualifiers
```nx
// `private` — GDPR personal data
// Cannot be: logged raw, sent unencrypted, stored without retention
type Email     = private String
type IPAddress = private String
type Name      = private String
type Phone     = private String
type Location  = private (f64, f64)

// `secret` — Credentials and keys
// All of `private` PLUS:
// - Zero-wiped from memory on scope exit
// - Never appears in error messages
// - Cannot be serialized to disk or network
type Password   = secret String
type APIKey     = secret String
type PrivateKey = secret Bytes
type Token      = secret String

// These are BUILT-IN — the compiler knows them
// You can define your own:
type SSN = private String     // now SSN gets all GDPR protections
```

### Privacy Type Behavior
```nx
// The compiler catches all of these:

fn bad_log(email: Email) {
    print(email)
    // ❌ COMPILE ERROR: `Email` is private
    // Use email.redact() or email.hash()
}

fn bad_send(password: Password, conn: HTTPConn) {
    conn.send(password)
    // ❌ COMPILE ERROR: `Password` is secret
    // Cannot transmit secret types
}

fn bad_store(key: APIKey) {
    db.insert("api_key", key)
    // ❌ COMPILE ERROR: `APIKey` is secret
    // Cannot persist secret types
}

// Correct patterns:
fn good_log(email: Email) {
    print(email.redact())     // "e***@***.com"
    print(email.hash())       // sha256 of email
    print(email.mask())       // "****@example.com"
}

fn good_auth(password: Password, hash: Bytes) -> bool {
    password.verify(hash)     // constant-time comparison, value never exposed
}
```

### Collection Types
```nx
[]T                    // slice / array
[N]T                   // fixed-size array
Map<K, V>              // hash map
Set<T>                 // hash set
Queue<T>               // FIFO
Chan<T>                // channel (concurrency)
Result<T>              // Ok(T) | Err(String)
Option<T>              // Some(T) | None  (also written T?)
```

---

## 6. THE @legal ANNOTATION SYSTEM

### Overview
`@legal` is a **required** annotation on any function that:
- Makes network requests
- Stores data to disk or database
- Returns `private` or `secret` types
- Processes data from external sources

The compiler **rejects** unannotated functions in these categories.

### Full Annotation Syntax
```nx
@legal(
    // REQUIRED
    basis: .public_data,          // legal basis (see below)
    purpose: "competitive research", // human-readable purpose

    // CONDITIONAL (required if personal_data: true)
    personal_data: false,
    
    // OPTIONAL
    jurisdiction:   [.us, .eu, .uk, .ca, .au],
    retain_for:     30.days,       // data retention limit
    robots_txt:     .respect,      // .respect | .ignore_if_legal | .ignore
    rate_limit:     2.per_second,
    lia_completed:  true,          // legitimate interest assessment done
    consent_ref:    "consent-v2",  // reference to consent record
    dpa_ref:        "dpa-2024-03", // data processing agreement reference
)
```

### Legal Basis Values
```nx
// Maps directly to GDPR Article 6

.public_data         // Publicly available data (hiQ v. LinkedIn)
.consent             // Explicit user consent — requires consent_ref
.legitimate_interest // Requires lia_completed: true
.research            // Academic, journalistic, public interest
.contract            // Necessary for contract performance
.vital_interests     // Emergency situations only
.legal_obligation    // Required by law
```

### Jurisdiction Values
```nx
.us    // CCPA, CFAA
.eu    // GDPR
.uk    // UK GDPR
.ca    // PIPEDA
.au    // Privacy Act 1988
.br    // LGPD
.jp    // APPI
.sg    // PDPA
.cn    // PIPL (note: strict restrictions)
.global // Most restrictive of all applicable laws
```

### Compiler-Generated Audit Log
Every `@legal`-annotated function automatically generates:
```json
{
  "timestamp": "2026-03-01T14:23:11Z",
  "function": "scrape_prices",
  "legal_basis": "public_data",
  "purpose": "competitive price monitoring",
  "personal_data": false,
  "jurisdiction": ["us", "eu"],
  "robots_txt": "respected",
  "rate_limit": "2/sec",
  "retain_until": "2026-03-31",
  "records_processed": 4821,
  "compliance_status": "COMPLIANT",
  "tallow_version": "0.1.0"
}
```

### Compile-Time Violations
```nx
// Accessing authenticated content without authorization basis:
@legal(basis: .public_data)
fn scrape_dashboard(url: URL) -> Data {
    fetch("https://example.com/dashboard/private")
    // ❌ COMPILE ERROR: URL pattern suggests authenticated content
    // Use basis: .contract or basis: .consent with auth credentials
}

// Storing personal data without retention:
@legal(basis: .consent, personal_data: true)
fn collect_emails(urls: []URL) -> []Email {
    // ❌ COMPILE ERROR: personal_data: true requires retain_for
}

// Storing forever:
@legal(basis: .consent, personal_data: true, retain_for: .forever)
fn collect_emails(urls: []URL) -> []Email {
    // ❌ COMPILE ERROR: .forever violates GDPR Art.5(1)(e)
    // Maximum retention must be finite and justified
}
```

### The `tallow audit` Command
```bash
tallow audit                    # audit current project
tallow audit --format json      # machine-readable
tallow audit --jurisdiction eu  # EU-specific compliance check
tallow audit --since 2026-01-01 # audit period

# Output:
# ✅ 12 functions audited
# ✅ All legal bases declared
# ✅ No personal data without retention limits
# ✅ All robots.txt rules configured
# ⚠️  WARNING: scrape_contacts() retains personal data for 365 days
#             GDPR recommendation: reduce to 90 days for this use case
# 
# Compliance report written to: audit/2026-03-01.json
```

---

## 7. CRYPTOGRAPHY PRIMITIVES

### Design Philosophy
Crypto is a method on the **type**, not an imported library function.

```nx
// NOT this (library approach):
import tallow.crypto
let sealed = crypto.encrypt(secret, algo: .aes_256)

// THIS (Tallow approach):
let sealed = secret.encrypt()        // crypto is a method on String
```

### Encryption
```nx
let data = "sensitive information"

// Default: ML-KEM-768 (NIST PQC standard)
let sealed = data.encrypt()

// Explicit algorithm
let sealed = data.encrypt(algo: .ml_kem_768)    // PQC (default)
let sealed = data.encrypt(algo: .aes_256_gcm)   // Classical
let sealed = data.encrypt(algo: .chacha20_poly) // Classical alt
let sealed = data.encrypt(algo: .hybrid)        // Both — X25519 + ML-KEM

// With key
let sealed = data.encrypt(key: keypair.public)

// Decrypt
let plain = sealed.decrypt(key: keypair.private) -> Result<String>
```

### Hashing
```nx
let password = "user-password" as Password

// Password hashing — Argon2id default (never use for data integrity)
let hash = password.hash()
let hash = password.hash(algo: .argon2id)       // default
let hash = password.hash(algo: .bcrypt)         // legacy compat
let hash = password.hash(algo: .scrypt)         // memory-hard alt

// Verify (constant-time)
let ok = password.verify(stored_hash) -> bool

// Data integrity hashing
let digest = data.hash()                         // BLAKE3 default
let digest = data.hash(algo: .blake3)            // default
let digest = data.hash(algo: .sha3_256)
let digest = data.hash(algo: .sha2_256)          // legacy compat
```

### Key Generation
```nx
// Asymmetric keypair
let keypair = KeyPair.generate()                 // ML-KEM-768 default
let keypair = KeyPair.generate(algo: .ml_kem_768)
let keypair = KeyPair.generate(algo: .ed25519)   // classical signing
let keypair = KeyPair.generate(algo: .x25519)    // classical KE

// Symmetric key
let key = SymKey.generate()                      // 256-bit default
let key = SymKey.generate(bits: 256)

// From seed (deterministic)
let keypair = KeyPair.from_seed(seed_bytes)

// Key serialization
let pem = keypair.public.to_pem()
let der = keypair.private.to_der()
let kp2 = KeyPair.from_pem(pem_string)?
```

### Signing
```nx
let keypair = KeyPair.generate(algo: .ml_dsa)    // PQC signing default

let signature = keypair.sign(data)
let valid     = keypair.verify(data, signature) -> bool

// With Ed25519 (classical)
let keypair = KeyPair.generate(algo: .ed25519)
let sig = keypair.sign(message)
```

### TLS / Secure Connections
```nx
// All connections default to TLS 1.3 with PQC hybrid
let conn = TLSConn.connect("example.com:443")

// Explicit config
let conn = TLSConn.connect("example.com:443",
    min_version: .tls13,
    key_exchange: .hybrid,      // X25519 + ML-KEM (default)
    verify_cert:  true          // default true
)

// mTLS
let conn = TLSConn.connect("example.com:443",
    client_cert: my_cert,
    client_key:  my_key
)
```

### Random
```nx
let bytes  = Random.bytes(32)         // cryptographically secure
let int    = Random.u64()
let token  = Random.token(length: 32) // URL-safe base64
let uuid   = Random.uuid()            // UUIDv4
```

---

## 8. NETWORKING & IPPool

### The `fetch` Builtin
```nx
// Simple fetch
let resp = fetch("https://example.com")

// With options
let resp = fetch("https://example.com",
    method:    .GET,
    timeout:   10.seconds,
    headers:   {"User-Agent": "tallow/0.1", "Accept": "text/html"},
    body:      nil,
    rotate_ip: true,            // use IPPool if available
    follow_redirects: true,     // default true
    max_redirects: 5
)

// Response type
resp.status    // u16 — 200, 404, etc.
resp.body      // Bytes
resp.text()    // String (UTF-8 decoded)
resp.json<T>() // Result<T> — parsed JSON
resp.headers   // Map<String, String>
resp.url       // final URL after redirects
resp.time_ms   // request duration
```

### IPPool — Core Networking Primitive
```nx
// Auto-scaling pool
let pool = IPPool {
    size:     .auto,            // runtime determines based on resources
    rotation: .per_request,     // new IP every request
    protocol: .socks5           // .socks5 | .http | .https
}

// Fixed size
let pool = IPPool {
    size:     10_000,
    rotation: .per_request
}

// High-performance (kernel bypass)
let pool = IPPool {
    size:    100_000,
    backend: .dpdk,             // DPDK kernel bypass — Linux only
    rotation: .per_request
}

// With proxy list
let pool = IPPool.from_file("proxies.txt")
let pool = IPPool.from_list(proxy_urls)

// Distributed (multiple nodes = one logical pool)
let pool = IPPool.distributed(
    nodes:             ["10.0.0.1", "10.0.0.2", "10.0.0.3"],
    total_connections: .unlimited,
    coordination:      .gossip
)
```

### Concurrent Requests
```nx
// Map over URLs — all run concurrently
let results = pool.map(urls) { url ->
    fetch(url, timeout: 5.seconds)
}
// results: []Response — order preserved

// With error handling
let results = pool.map(urls) { url ->
    fetch(url, timeout: 5.seconds)?   // ? propagates errors
}
// results: Result<[]Response>

// Filter and transform inline
let prices = pool.map(urls) { url ->
    let resp = fetch(url)?
    parse_price(resp.body)?
}
.filter_ok()   // drop errors, keep Ok values
.flatten

// Controlled concurrency
let results = pool.map(urls,
    concurrency: 100,           // max 100 at once
    delay:       100.ms         // 100ms between batches
) { url ->
    fetch(url)
}

// Rate-limited
let results = pool.map_ratelimited(urls,
    rate: 10.per_second
) { url ->
    fetch(url)
}
```

### Auto Kernel Tuning
```nx
// Runtime auto-configures kernel for scale
// All changes are logged and reversed on program exit

@requires_scale(.high)          // signals to runtime: tune for high load
fn main() {
    // Runtime sets:
    // fs.file-max = 20,000,000
    // net.ipv4.ip_local_port_range = 1024 65535
    // net.ipv4.tcp_tw_reuse = 1
    // net.core.somaxconn = 65535
    // All changes logged to /tmp/tallow-kernel-changes.log
    // Reversed on exit via defer
}
```

### Connection Scaling Reference

| Pool Size | RAM Required | Backend | Use Case |
|-----------|-------------|---------|----------|
| 10K | 20MB | epoll | Standard workloads |
| 100K | 200MB | io_uring | High-throughput scraping |
| 1M | 2GB | io_uring + tuned kernel | Enterprise data collection |
| 10M+ | 20GB | DPDK | Maximum scale |
| Unlimited | Distributed | Multi-node | No ceiling |

---

## 9. AGENT TASK SYSTEM

### Overview
`@agent_task` declares a function as an autonomous unit with compiler-enforced permission boundaries. Agents cannot exceed their declared permissions — not at runtime, at compile time.

### Syntax
```nx
@agent_task(
    id:           task_id,
    timeout:      60.seconds,
    max_requests: 1000,
    can_write:    false,        // cannot write to filesystem
    can_store:    false,        // cannot write to database
    can_spawn:    false,        // cannot spawn child agents
    memory_limit: 512.mb
)
@legal(basis: .public_data, purpose: "market research")
async fn research_prices(query: String) -> EncryptedResult {
    let urls  = discover_urls(query)
    let pages = pool.map(urls) { url -> fetch(url) }
    let data  = extract_prices(pages)
    return data.encrypt()       // always encrypt agent output
}
```

### Agent Permissions
```nx
// All permissions default to FALSE — must be explicitly granted
can_write:    bool  // filesystem write access
can_read:     bool  // filesystem read access (default: true for own workspace)
can_store:    bool  // database write access
can_query:    bool  // database read access
can_spawn:    bool  // spawn child agents
can_network:  bool  // make network requests (default: true)
can_execute:  bool  // execute shell commands (dangerous — off by default)
memory_limit: Bytes // max memory consumption
timeout:      Duration // hard timeout — agent is killed after this
max_requests: u32   // max outbound HTTP requests
```

### Multi-Agent Orchestration
```nx
// Orchestrator agent — spawns sub-agents
@agent_task(
    id:        task_id,
    can_spawn: true,
    timeout:   5.minutes
)
async fn orchestrate_research(topics: []String) -> []EncryptedResult {
    // Spawn one sub-agent per topic — run concurrently
    topics.parallel_map { topic ->
        research_prices(topic).await
    }
}

// Each sub-agent runs in isolated sandbox
// Cannot access other agents' memory
// Compiler verifies permission boundaries at compile time
```

### Calling Agents
```nx
// Async call
let result = research_prices("gpu prices 2026").await

// With timeout override (cannot exceed @agent_task timeout)
let result = research_prices("query").await(timeout: 30.seconds)

// Fire and forget
research_prices("query").spawn()

// Collect multiple
let results = [
    research_prices("topic-a"),
    research_prices("topic-b"),
    research_prices("topic-c")
].await_all()
```

---

## 10. ERROR HANDLING

### Result Type
```nx
// All fallible functions return Result<T>
fn divide(a: f64, b: f64) -> Result<f64> {
    if b == 0.0 { return Err("division by zero") }
    Ok(a / b)
}

// Rich error types
fn parse_config(path: String) -> Result<Config> {
    let file = read_file(path)?        // ? propagates Err upward
    let cfg  = Config.parse(file)?
    Ok(cfg)
}
```

### Error Propagation
```nx
// `?` operator — propagate error upward
fn process(path: String) -> Result<Data> {
    let raw   = read_file(path)?
    let parsed = parse(raw)?
    let valid  = validate(parsed)?
    Ok(valid)
}

// `bail` — early return with error message
fn process(data: Bytes) -> Result<String> {
    if data.len == 0 { bail "empty input" }
    if data.len > 1_000_000 { bail "input too large: {data.len} bytes" }
    Ok(data.decode())
}

// `bail_if` — conditional bail
fn process(data: Bytes) -> Result<String> {
    bail_if data.len == 0, "empty input"
    Ok(data.decode())
}
```

### Pattern Matching on Results
```nx
// match expression
let value = compute(x, y) match {
    Ok(v)    -> v
    Err(msg) -> { log(msg); 0.0 }
}

// if-let
if let Ok(data) = fetch("https://example.com") {
    process(data)
}

// unwrap_or (never panics)
let value = compute(x, y).unwrap_or(0.0)
let value = compute(x, y).unwrap_or_else { err -> log(err); 0.0 }

// Collecting results from map
let results: []Result<Data> = urls.map { url -> fetch(url) }
let ok_only  = results.filter_ok()           // drop errors
let all_ok   = results.collect_ok()?         // fail if any error
let (ok, err) = results.partition_result()   // split into two lists
```

### Panic (Last Resort)
```nx
// Panics are explicit and rare
// Use only for truly unrecoverable states
fn init_required_resource() -> Resource {
    Resource.load() catch { err ->
        panic("cannot start: required resource failed: {err}")
    }
}
```

---

## 11. STANDARD LIBRARY STRUCTURE

```
tallow.http          — HTTP client/server
tallow.html          — HTML parsing, CSS selectors
tallow.crypto        — All cryptographic primitives
tallow.net           — IPPool, sockets, DNS, TLS
tallow.fs            — Filesystem operations
tallow.db            — Database connections (pg, sqlite, redis)
tallow.json          — JSON parse/serialize
tallow.legal         — @legal runtime + audit log generation
tallow.agent         — Agent task runtime
tallow.time          — Time, duration, timezone
tallow.log           — Structured logging (privacy-aware)
tallow.env           — Environment variables
tallow.process       — Process management
tallow.sync          — Channels, mutexes, atomics
tallow.test          — Testing framework
tallow.fmt           — String formatting
tallow.math          — Math utilities
tallow.rand          — CSPRNG
tallow.regex         — Regular expressions
tallow.url           — URL parsing/manipulation
tallow.cli           — CLI argument parsing
tallow.config        — Config file parsing (TOML/YAML/JSON)
tallow.compress      — gzip/zstd/brotli
tallow.mime          — MIME type detection
```

### Key Module: `tallow.http`
```nx
import tallow.http

// Client
let client = http.Client {
    timeout:    30.seconds,
    user_agent: "tallow/0.1",
    follow_redirects: true
}

let resp = client.get("https://example.com")?
let resp = client.post("https://api.example.com/data",
    body: data.to_json(),
    headers: {"Content-Type": "application/json"}
)?

// Server
let server = http.Server { port: 8080 }

server.get("/") { req -> 
    http.Response.ok("hello from tallow")
}

server.post("/data") { req ->
    let body = req.json<InputData>()?
    let result = process(body)
    http.Response.json(result)
}

server.listen()
```

### Key Module: `tallow.log`
```nx
import tallow.log

// Privacy-aware logging — automatically redacts private types
log.info("processing user {email}")         // logs "processing user e***@***.com"
log.info("processing user {email.redact()}") // explicit redact
log.info("processing user {email.hash()}")   // logs hash

// Structured logging
log.info("request complete",
    status:   resp.status,
    duration: elapsed,
    url:      url           // URL is not private, logged as-is
)

// Log levels
log.debug("detail: {data}")
log.info("started processing")
log.warn("rate limit approaching: {count}/{max}")
log.error("failed to connect: {err}")
log.fatal("unrecoverable: {err}")  // exits after logging
```

---

## 12. COMPILER ARCHITECTURE

### Phase 1: Bootstrap Target
- **Frontend**: Hand-written lexer + recursive descent parser in Rust
- **IR**: Custom typed AST → LLVM IR
- **Backend**: LLVM (x86-64, ARM64, RISC-V)
- **Self-hosting**: Tallow compiler written in Tallow (milestone target)

### Compilation Pipeline
```
Source (.tl)
    ↓
Lexer → Token stream
    ↓
Parser → AST
    ↓
Type checker
  ├── Privacy type flow analysis
  ├── @legal annotation validation
  ├── @agent_task permission verification
  └── Secret type scope tracking
    ↓
Comptime execution (const evaluation)
    ↓
Borrow/lifetime analysis
    ↓
IR generation
    ↓
LLVM optimization passes
    ↓
Native binary / WASM
```

### The `@legal` Compiler Pass
```
1. Collect all functions touching network/storage
2. For each: verify @legal annotation present
3. Validate legal basis is appropriate for return types
   - Functions returning `private` types need personal_data: true
   - Functions with Email/Phone/etc. require GDPR-compliant basis
4. Validate retention periods (no .forever for personal data)
5. Generate audit log schema for each annotated function
6. Emit audit log calls into IR (runs at runtime, zero overhead path)
```

### The Privacy Type Pass
```
1. Walk entire AST tracking `private` and `secret` type values
2. At each usage site, verify:
   - Not passed to print/log without .redact() or .hash()
   - Not serialized without explicit consent
   - Not returned from functions with wrong @legal basis
3. For `secret` types additionally:
   - Insert zero-wipe at end of every scope containing secret value
   - Block all serialization paths at IR level
   - Verify never appears in string interpolation without explicit method
```

### Target Platforms (Phase 1)
- Linux x86-64 (primary)
- Linux ARM64
- macOS ARM64 (Apple Silicon)
- macOS x86-64
- WebAssembly (WASI)

### Target Platforms (Phase 2)
- Windows x64
- Linux RISC-V
- Bare metal (no OS)
- iOS / Android (via WASM or direct)

---

## 13. BUILD TOOLCHAIN

### `tallow.toml` — Project Manifest
```toml
[package]
name    = "my-scraper"
version = "0.1.0"
author  = "Your Name"
license = "MIT"

[dependencies]
tallow-html   = "0.3"
tallow-db     = "0.2"

[legal]
# Default legal settings for the project
default_jurisdiction = ["us", "eu"]
default_robots_txt   = "respect"
audit_log_path       = "logs/audit"

[build]
target   = "x86_64-linux"
optimize = "release"            # debug | release | size

[runtime]
ip_pool_size    = 10000
log_level       = "info"
audit_enabled   = true
```

### CLI Commands
```bash
# Create new project
tallow new my-project
tallow new my-project --template scraper
tallow new my-project --template agent
tallow new my-project --template api

# Build
tallow build                      # debug build
tallow build --release            # optimized
tallow build --target wasm        # WebAssembly
tallow build --target arm64-linux # cross-compile

# Run
tallow run                        # build + run
tallow run main.tl               # run specific file
tallow run -- --arg1 val1         # pass args to program

# Test
tallow test                       # run all tests
tallow test --filter "http"       # run matching tests
tallow test --coverage            # with coverage report

# Audit
tallow audit                      # full compliance audit
tallow audit --format json        # machine-readable
tallow audit --jurisdiction eu    # jurisdiction-specific

# Package management
tallow add tallow-html              # add dependency
tallow remove tallow-html           # remove dependency
tallow update                     # update all dependencies
tallow list                       # list installed packages

# Tools
tallow fmt                        # format code (opinionated)
tallow lint                       # static analysis
tallow check                      # type-check without building
tallow doc                        # generate documentation
```

### Project Structure
```
my-scraper/
├── tallow.toml           # project manifest
├── src/
│   ├── main.tl         # entry point
│   ├── scraper.tl      # scraping logic
│   ├── parser.tl       # HTML parsing
│   └── models.tl       # data types
├── tests/
│   ├── scraper_test.tl
│   └── parser_test.tl
├── logs/
│   └── audit/          # auto-generated compliance logs
└── tallow.lock           # locked dependency versions
```

---

## 14. ROADMAP

### Phase 1 — Foundation (Months 1-12)
- [ ] Lexer + parser (Rust-implemented)
- [ ] Type checker with privacy type analysis
- [ ] `@legal` annotation pass + audit log generation
- [ ] LLVM IR generation
- [ ] Linux x86-64 binary output
- [ ] Core stdlib: `tallow.http`, `tallow.crypto`, `tallow.net`, `tallow.legal`
- [ ] `IPPool` with epoll backend (100K connections)
- [ ] `tallow build`, `tallow run`, `tallow audit` CLI
- [ ] LSP server (VS Code + Neovim support)
- [ ] tallow-lang.org website

### Phase 2 — Scale (Months 12-24)
- [ ] DPDK backend for IPPool (10M+ connections)
- [ ] Distributed IPPool (multi-node)
- [ ] `@agent_task` system
- [ ] WebAssembly target
- [ ] macOS + Windows support
- [ ] Package registry (pkg.tallow-lang.org)
- [ ] Self-hosted compiler (Tallow compiling Tallow)
- [ ] Legal database auto-update module

### Phase 3 — Ecosystem (Years 2-5)
- [ ] GPU offload stdlib
- [ ] Formal verification integration
- [ ] Browser runtime
- [ ] Mobile compilation
- [ ] 10,000+ verified packages
- [ ] Enterprise compliance tooling
- [ ] ISO standardization proposal

---

## 15. FULL CODE EXAMPLES

### Example 1: Compliant Price Scraper
```nx
// price_scraper.tl

@legal(
    basis:        .public_data,
    jurisdiction: [.us, .eu],
    personal_data: false,
    purpose:      "competitive price monitoring",
    retain_for:   7.days,
    robots_txt:   .respect,
    rate_limit:   2.per_second
)
fn scrape_competitors(domains: []Domain) -> Result<[]Price> {
    let pool = IPPool {
        size:     10_000,
        rotation: .per_request
    }

    let urls = domains.map { d -> "https://{d}/products" }

    let pages = pool.map(urls,
        concurrency: 50,
        delay: 500.ms
    ) { url ->
        fetch(url, timeout: 5.seconds)?
    }?

    let prices = pages
        .filter  { p -> p.status == 200 }
        .map     { p -> parse_prices(p.body)? }
        .flatten

    Ok(prices)
}

fn parse_prices(html: Bytes) -> Result<[]Price> {
    let doc = tallow.html.parse(html)
    doc.select(".price")
       .map { el ->
           let text  = el.text().trim()
           let value = text.parse::<f64>()?
           Ok(Price { value: value, currency: "USD" })
       }
       .collect_ok()
}

fn main() {
    let domains: []Domain = [
        "competitor-a.com",
        "competitor-b.com",
        "competitor-c.com"
    ]

    let prices = scrape_competitors(domains) match {
        Ok(p)  -> p
        Err(e) -> {
            log.error("scrape failed: {e}")
            exit(1)
        }
    }

    prices.each { p ->
        log.info("price: {p.domain} = {p.value} {p.currency}")
    }
}
```

### Example 2: PQC-Encrypted Data Pipeline
```nx
// pipeline.tl

struct Pipeline {
    keypair: KeyPair,
    pool:    IPPool
}

impl Pipeline {
    fn new() -> Pipeline {
        Pipeline {
            keypair: KeyPair.generate(),          // ML-KEM-768 default
            pool:    IPPool { size: .auto, rotation: .per_request }
        }
    }

    @legal(basis: .research, purpose: "public data aggregation", retain_for: 30.days)
    fn collect(self, sources: []URL) -> Result<EncryptedBatch> {
        let raw = self.pool.map(sources) { url ->
            fetch(url, timeout: 10.seconds)?
        }?

        let processed = raw
            .filter { r -> r.status == 200 }
            .map    { r -> r.json::<DataRecord>()? }
            .collect_ok()?

        let batch = DataBatch {
            records:   processed,
            collected: now(),
            count:     processed.len
        }

        // Encrypt with PQC before returning
        Ok(batch.to_json().encrypt(key: self.keypair.public))
    }

    fn decrypt(self, encrypted: EncryptedBatch) -> Result<DataBatch> {
        let json = encrypted.decrypt(key: self.keypair.private)?
        json.parse::<DataBatch>()
    }
}

fn main() {
    let pipeline = Pipeline.new()

    let sources: []URL = [
        "https://api.source-a.com/data",
        "https://api.source-b.com/feed"
    ]

    let encrypted = pipeline.collect(sources) match {
        Ok(e)  -> e
        Err(e) -> { log.fatal("collection failed: {e}"); exit(1) }
    }

    log.info("collected and encrypted {encrypted.record_count} records")

    // Decrypt when needed
    let data = pipeline.decrypt(encrypted)?
    data.records.each { r -> process_record(r) }
}
```

### Example 3: Privacy-Safe User Processing
```nx
// users.tl

struct User {
    id:    u64,
    email: Email,       // private type — GDPR personal data
    name:  Name,        // private type
    token: Token,       // secret type — never logs, never serializes
}

@legal(
    basis:        .contract,
    personal_data: true,
    jurisdiction: [.eu],
    purpose:      "user account management",
    retain_for:   365.days
)
fn create_user(email: Email, name: Name, password: Password) -> Result<User> {
    let hashed_password = password.hash()     // Argon2id, value never stored

    let user = User {
        id:    db.next_id(),
        email: email,
        name:  name,
        token: Random.token(length: 32) as Token
    }

    db.users.insert(user)?
    Ok(user)
}

fn log_activity(user: User, action: String) {
    // Compiler enforces: email and name cannot be logged raw
    log.info("user {user.id} performed {action}")
    // user.id is u64 — not private, logs fine
    // user.email would fail: ❌ COMPILE ERROR if not redacted
}

fn send_welcome(user: User) -> Result<()> {
    // Token is secret — cannot be included in any message directly
    let link = "https://app.example.com/verify?id={user.id}"
    // user.token in a URL string would fail: ❌ COMPILE ERROR

    tallow.email.send(
        to:      user.email,         // Email type — encrypted in transit automatically
        subject: "Welcome {user.name.first()}",
        body:    "Click to verify: {link}"
    )
}
```

### Example 4: Autonomous Research Agent
```nx
// research_agent.tl

@agent_task(
    id:           task_id,
    timeout:      2.minutes,
    max_requests: 500,
    can_write:    false,
    can_store:    false,
    memory_limit: 256.mb
)
@legal(
    basis:        .research,
    personal_data: false,
    purpose:      "public market intelligence",
    retain_for:   90.days
)
async fn research_market(sector: String, depth: u32) -> Result<EncryptedReport> {
    let pool = IPPool { size: 1000, rotation: .per_request }

    // Step 1: Discover sources
    let query_urls = build_queries(sector)
    let sources    = pool.map(query_urls) { url ->
        fetch(url, timeout: 5.seconds)?
    }?

    // Step 2: Extract data
    let articles = sources
        .filter { r -> r.status == 200 }
        .map    { r -> extract_articles(r.body)? }
        .flatten

    // Step 3: If deep research, recurse (agent cannot spawn without permission)
    let all_data = if depth > 1 && articles.len > 0 {
        let sub_urls = articles.map { a -> a.source_url }
        let deeper   = pool.map(sub_urls.take(50)) { url ->
            fetch(url)?
        }?
        articles + extract_articles_batch(deeper)?
    } else {
        articles
    }

    // Step 4: Compile and encrypt report
    let report = Report {
        sector:   sector,
        articles: all_data,
        count:    all_data.len,
        generated: now()
    }

    Ok(report.to_json().encrypt())    // always encrypt output
}

fn main() {
    let sectors = ["semiconductors", "AI infrastructure", "quantum computing"]

    let reports = sectors.parallel_map { sector ->
        research_market(sector, depth: 2).await
    }

    reports.each_ok { encrypted ->
        let report = encrypted.decrypt(key: config.master_key)?
        save_report(report)
    }
}
```

---

## APPENDIX A: DESIGN DECISIONS LOG

| Decision | Choice | Rationale |
|----------|--------|-----------|
| Mutability | `let` / `var` | Rust/Swift precedent, instantly familiar |
| Error handling | `Result<T>` + `?` | No exceptions, errors are values |
| Null safety | `T?` optional | Explicit, no null pointer exceptions |
| Concurrency | `pool.map()` | Hide complexity, expose simplicity |
| Crypto default | ML-KEM-768 | NIST PQC standard, post-quantum ready |
| Password hashing | Argon2id | Current best practice, memory-hard |
| Privacy tracking | Type qualifiers | Flow through type system automatically |
| Legal compliance | Compile-time | Errors caught before deployment, not after fines |
| String interpolation | `"{variable}"` | Python/Swift style, clean and readable |
| Number literals | `100_000` | Readability for large numbers |
| Implicit return | Yes | Cleaner function bodies |
| Semicolons | Optional | Statement-ending context is clear |

---

## APPENDIX B: TALLOW vs RUST QUICK COMPARISON

```
// Rust
use reqwest;
use tokio;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let resp = reqwest::get("https://example.com")
        .await?
        .text()
        .await?;
    println!("{}", resp);
    Ok(())
}

// Tallow
fn main() {
    let resp = fetch("https://example.com").text()
    print(resp)
}
```

Tallow is more concise for application code while matching Rust's safety guarantees — and adding privacy + legal guarantees Rust doesn't have.

---

## APPENDIX C: GLOSSARY

| Term | Definition |
|------|-----------|
| `@legal` | Compile-time annotation declaring legal basis for data operations |
| `@agent_task` | Declares an autonomous function with permission boundaries |
| `private` | Type qualifier: GDPR personal data — compiler-tracked |
| `secret` | Type qualifier: credentials — zero-wiped, never logged |
| `IPPool` | First-class type for managing concurrent IP connections |
| `bail` | Early return with error from a Result function |
| `?` operator | Propagate Result error up the call stack |
| `.redact()` | Method on private types: returns safe-to-log version |
| PQC | Post-quantum cryptography (ML-KEM, ML-DSA) |
| `tallow audit` | CLI command generating legal compliance report |
| comptime | Compile-time execution — zero runtime cost |
| io_uring | Linux kernel interface for async I/O (high performance) |
| DPDK | Data Plane Development Kit — kernel bypass networking |

---

*End of Tallow Complete Design Documentation*  
*Generated: 2026-03-01*  
*Session: tallow-lang-design*  
*Next step: Compiler bootstrap (Rust → Tallow)*
