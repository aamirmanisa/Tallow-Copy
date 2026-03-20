# Phase 26: Stdlib & Package Evolution - Research

**Researched:** 2026-03-06
**Domain:** Package management (workspaces, registry, legal propagation, interface files, script runner) + Stdlib extensions (fs.watch, io_uring, HTML parsing, ML-DSA, raw sockets)
**Confidence:** HIGH

## Summary

Phase 26 extends the existing package manager (`src/pkg/`) with workspace support, a hosted registry server, cross-package legal propagation, interface files, and a script runner. It also adds five new stdlib capabilities: filesystem watching, io_uring async I/O, HTML parsing with CSS selectors, ML-DSA post-quantum signatures, and raw TCP/UDP socket servers.

The existing package infrastructure (PubGrub resolver, BLAKE3 lockfile, .tar.zst archives, LocalRegistry with PackageRegistry trait) provides a solid foundation. Workspace support follows Cargo's proven model. The hosted registry is a thin REST API over the existing LocalRegistry. Legal propagation requires metadata in package archives and a new composition pass. The stdlib extensions map cleanly to well-established Rust crates (notify, scraper, ml-dsa) with the interpreter's dispatch pattern already proven across 15 modules.

**Primary recommendation:** Build workspace support as a manifest.rs extension with virtual manifests, implement the registry as an axum HTTP server wrapping LocalRegistry, and add stdlib modules via the established dispatch pattern using scraper (HTML), notify (fs.watch), and ml-dsa (signatures).

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| PKGX-01 | Workspace support with shared lockfile and inter-package dependencies | Cargo workspace model documented; manifest.rs needs `[workspace]` section parsing; resolver needs workspace member awareness |
| PKGX-02 | Hosted package registry server with publish/search/download | REST API design from Cargo registry spec; axum server wrapping existing LocalRegistry + PackageRegistry trait |
| PKGX-03 | @legal propagation through transitive dependency tree | New `[legal]` metadata in package manifests; LegalRequirements struct in lockfile; composition rules documented |
| PKGX-04 | Package interface files (.nxi) for cross-package type checking | Type signature extraction from AST; serialization format; consumer integration in typeck.rs |
| PKGX-05 | Script runner with inline dependency declarations | Comment-block manifest parsing (PEP 723 / cargo-script model); temp project creation; auto-install + run |
| STDX-01 | fs.watch(path) for filesystem change notifications | notify 8.x crate; callback-based watcher exposed through stdlib dispatch |
| STDX-02 | io_uring backend for async filesystem I/O (Linux only) | io-uring 0.7 crate; feature-gated Linux-only implementation; read/write/stat acceleration |
| STDX-03 | html.parse(str) with CSS selector queries returning typed DOM nodes | scraper crate (html5ever + selectors); maps to existing stdlib/html.tl API stubs |
| STDX-04 | ML-DSA post-quantum digital signature generation and verification | ml-dsa crate (FIPS 204); MlDsa65 parameter set; integrates with existing crypto.rs dispatch |
| STDX-05 | net.listen() raw TCP/UDP socket server with connection handling | std::net::TcpListener/UdpSocket; follows http.rs listener pattern with global handle storage |
</phase_requirements>

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| scraper | 0.22 | HTML parsing + CSS selectors | Wraps html5ever (Servo's parser) + selectors; 62M+ downloads; browser-grade parsing |
| notify | 8.2 | Cross-platform filesystem watching | Used by rust-analyzer, deno, cargo-watch; auto-selects best backend per OS |
| ml-dsa | 0.3 | ML-DSA post-quantum signatures (FIPS 204) | RustCrypto ecosystem; pure Rust; MlDsa44/65/87 parameter sets |
| axum | 0.8 | Registry HTTP server | Tokio ecosystem (already have tokio dep); lightweight, composable |
| io-uring | 0.7 | Linux io_uring syscall interface | Maintained by tokio-rs; low-level ring buffer ops |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| html5ever | (via scraper) | HTML5 spec-compliant parser | Pulled transitively by scraper |
| selectors | (via scraper) | CSS selector engine | Pulled transitively by scraper |
| ego-tree | (via scraper) | Tree data structure for DOM | Pulled transitively by scraper |
| tower-http | 0.6 | CORS, compression for registry server | Only if registry needs middleware |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| scraper | lol_html (Cloudflare) | Streaming parser, better for huge docs but no CSS selectors on full DOM |
| notify | inotify (Linux-only) | Lower-level but not cross-platform |
| axum | warp or actix-web | axum is simpler, already use tokio |
| ml-dsa | pqcrypto-mldsa | C bindings via pqclean; ml-dsa is pure Rust, consistent with ml-kem already in deps |

**Installation:**
```bash
cargo add scraper@0.22 notify@8.2 ml-dsa@0.3 axum@0.8
# io-uring is Linux-only, behind feature flag
cargo add io-uring@0.7 --optional
```

**Cargo.toml additions:**
```toml
scraper = "0.22"
notify = "8.2"
ml-dsa = "0.3"
axum = { version = "0.8", features = ["json"] }
io-uring = { version = "0.7", optional = true }

[features]
io-uring-backend = ["dep:io-uring"]
```

## Architecture Patterns

### Package Manager Extensions (src/pkg/)
```
src/pkg/
├── mod.rs              # add workspace, server, interface, script modules
├── manifest.rs         # EXTEND: parse [workspace] section
├── workspace.rs        # NEW: workspace discovery, member resolution
├── server.rs           # NEW: axum registry HTTP server
├── interface.rs        # NEW: .nxi file generation and parsing
├── script.rs           # NEW: inline dependency script runner
├── legal_meta.rs       # NEW: cross-package legal metadata
├── resolver.rs         # EXTEND: workspace-aware resolution
├── lockfile.rs         # EXTEND: workspace-level lockfile
├── registry.rs         # EXTEND: HTTP registry client (RemoteRegistry)
└── ... (existing files unchanged)
```

### Stdlib Extensions (src/stdlib/)
```
src/stdlib/
├── mod.rs              # add html dispatch arm
├── html.rs             # NEW: scraper-based HTML parsing
├── fs.rs               # EXTEND: add fs.watch via notify
├── net.rs              # EXTEND: add net.listen TCP/UDP
├── crypto.rs           # EXTEND: add ML-DSA sign/verify
└── ... (existing files unchanged)
```

### Pattern 1: Workspace Manifest
**What:** Root tallow.toml with `[workspace]` section listing member packages
**When to use:** Monorepo layouts with multiple packages sharing dependencies

```toml
# Root tallow.toml (virtual manifest — no [package])
[workspace]
members = ["crates/*", "tools/cli"]
shared_dependencies = true    # single lockfile at root

# Or non-virtual (root is also a package)
[package]
name = "my-app"
version = "0.1.0"

[workspace]
members = ["libs/core", "libs/utils"]
```

**Data structures:**
```rust
// In manifest.rs
#[derive(Debug, Clone)]
pub struct WorkspaceManifest {
    pub members: Vec<String>,           // glob patterns
    pub exclude: Vec<String>,           // exclusion patterns
    pub shared_dependencies: bool,      // default true
}

#[derive(Debug, Clone)]
pub struct Manifest {
    pub name: String,
    pub version: Version,
    pub author: Option<String>,
    pub license: Option<String>,
    pub dependencies: HashMap<String, DependencySpec>,
    pub workspace: Option<WorkspaceManifest>,    // NEW
    pub legal: Option<LegalMetadata>,            // NEW for PKGX-03
}
```

### Pattern 2: Remote Registry (HTTP Client)
**What:** PackageRegistry trait implementation that fetches from a hosted server
**When to use:** `tallow add`, `tallow search` against pkg.tallow-lang.org

```rust
// In registry.rs — add alongside existing LocalRegistry
pub struct RemoteRegistry {
    base_url: String,     // "https://pkg.tallow-lang.org"
    cache: GlobalCache,   // local cache for downloaded packages
}

impl PackageRegistry for RemoteRegistry {
    fn available_versions(&self, package: &str) -> Result<Vec<Version>> {
        // GET /api/v1/crates/{package}/versions
        let resp = ureq::get(&format!("{}/api/v1/crates/{}/versions", self.base_url, package))
            .call()?;
        // Parse JSON response into Vec<Version>
    }

    fn dependencies(&self, package: &str, version: &Version) -> Result<HashMap<String, VersionReq>> {
        // GET /api/v1/crates/{package}/{version}/deps
    }
}
```

### Pattern 3: Registry Server (axum)
**What:** HTTP server exposing LocalRegistry via REST API
**When to use:** `tallow registry serve` to host pkg.tallow-lang.org

```rust
// In server.rs
use axum::{Router, routing::{get, put}, extract::{Path, State, Multipart}, Json};

pub struct RegistryState {
    registry: LocalRegistry,
}

pub fn registry_router(state: RegistryState) -> Router {
    Router::new()
        .route("/api/v1/crates", get(search_crates))
        .route("/api/v1/crates/new", put(publish_crate))
        .route("/api/v1/crates/:name/versions", get(list_versions))
        .route("/api/v1/crates/:name/:version/download", get(download_crate))
        .route("/api/v1/crates/:name/:version/deps", get(get_dependencies))
        .with_state(state)
}
```

### Pattern 4: Legal Metadata in Packages
**What:** Legal requirements declared in tallow.toml, stored in package metadata, composed transitively
**When to use:** Any package that has @legal-annotated functions

```toml
# In tallow.toml
[legal]
requires_basis = ["public_data", "research"]    # callers must have one of these
personal_data = true                             # this package processes PII
min_retention = "30.days"                        # minimum retention consumers must declare
jurisdictions = ["eu", "us"]                     # applicable jurisdictions
```

```rust
// In legal_meta.rs
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LegalMetadata {
    pub requires_basis: Vec<String>,
    pub personal_data: bool,
    pub min_retention: Option<String>,
    pub jurisdictions: Vec<String>,
}

// Composition: union of all transitive requirements
pub fn compose_legal_requirements(
    deps: &[LegalMetadata],
) -> ComposedLegalRequirements {
    ComposedLegalRequirements {
        required_bases: deps.iter()
            .flat_map(|d| d.requires_basis.iter().cloned())
            .collect::<HashSet<_>>(),
        personal_data: deps.iter().any(|d| d.personal_data),
        max_min_retention: deps.iter()
            .filter_map(|d| d.min_retention.as_ref())
            .max()  // most restrictive
            .cloned(),
        all_jurisdictions: deps.iter()
            .flat_map(|d| d.jurisdictions.iter().cloned())
            .collect::<HashSet<_>>(),
    }
}
```

### Pattern 5: Interface Files (.nxi)
**What:** Stripped type declarations for cross-package type checking without source
**When to use:** Published packages expose .nxi files for consumers

```
// example.nxi — generated from example package
// Auto-generated by tallow, do not edit
@interface(package: "example", version: "1.0.0")

struct Config {
    host: String,
    port: u16,
    timeout: Duration,
}

fn parse_config(path: String) -> Result<Config>

@legal(requires_basis: ["public_data"])
fn fetch_data(url: String) -> Result<Data>

enum Status {
    Active,
    Inactive,
    Pending(reason: String),
}
```

```rust
// In interface.rs
pub struct InterfaceFile {
    pub package: String,
    pub version: Version,
    pub structs: Vec<StructDecl>,
    pub functions: Vec<FnSignature>,
    pub enums: Vec<EnumDecl>,
    pub legal_requirements: Option<LegalMetadata>,
}

pub fn generate_interface(ast: &[Stmt]) -> InterfaceFile {
    // Walk AST, extract public declarations, strip function bodies
}

pub fn parse_interface(content: &str) -> Result<InterfaceFile> {
    // Parse .nxi format back into type declarations
}
```

### Pattern 6: Script Runner
**What:** `tallow run --script file.tl` with inline deps in comment block
**When to use:** Single-file scripts that need dependencies

```nx
// /// script
// dependencies = ["tallow-html = 0.3", "tallow-db = 0.2"]
// ///

import tallow.html
let doc = html.parse(fetch("https://example.com").body)
print(doc.select("h1").first().text())
```

```rust
// In script.rs
pub struct InlineManifest {
    pub dependencies: HashMap<String, DependencySpec>,
}

pub fn parse_inline_manifest(source: &str) -> Option<InlineManifest> {
    // Find "// /// script" ... "// ///" block
    // Parse TOML content between markers
}

pub fn run_script(path: &Path) -> Result<()> {
    let source = std::fs::read_to_string(path)?;
    if let Some(manifest) = parse_inline_manifest(&source) {
        // 1. Create temp project dir
        // 2. Write tallow.toml with extracted deps
        // 3. Run auto_install (from pkg/cli.rs)
        // 4. Execute the script with deps available
    }
}
```

### Pattern 7: HTML Parsing via scraper
**What:** Wrap scraper crate in stdlib/html.rs dispatch
**When to use:** html.parse() and Document/Element methods

```rust
// In stdlib/html.rs
use scraper::{Html, Selector, ElementRef};

// Store parsed documents in a global map keyed by ID
static HTML_DOCS: LazyLock<Mutex<HashMap<u64, Html>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static DOC_ID: AtomicU64 = AtomicU64::new(1);

pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "parse" => Some(html_parse(args)),
        _ => None,
    }
}

fn html_parse(args: Vec<Value>) -> StdlibResult {
    let input = args.first().map(|v| v.as_string())
        .ok_or("html.parse: expected string argument")?;
    let doc = Html::parse_document(&input);
    let id = DOC_ID.fetch_add(1, Ordering::Relaxed);
    HTML_DOCS.lock().unwrap().insert(id, doc);
    Ok(Value::Struct {
        name: "Document".to_string(),
        fields: vec![("_id".to_string(), Value::Int(id as i128))],
    })
}

// Document.select(selector) -> []Element
fn doc_select(object: &Value, args: Vec<Value>) -> StdlibResult {
    let doc_id = get_doc_id(object)?;
    let selector_str = args.first().map(|v| v.as_string())
        .ok_or("select: expected selector string")?;
    let selector = Selector::parse(&selector_str)
        .map_err(|e| format!("invalid CSS selector: {e:?}"))?;
    let docs = HTML_DOCS.lock().unwrap();
    let doc = docs.get(&doc_id).ok_or("document not found")?;
    let elements: Vec<Value> = doc.select(&selector)
        .map(|el| element_to_value(el))
        .collect();
    Ok(Value::Array(elements))
}
```

### Pattern 8: fs.watch via notify
**What:** Callback-driven filesystem watcher in stdlib/fs.rs
**When to use:** fs.watch(path) in Tallow code

```rust
// In stdlib/fs.rs — add to dispatch
use notify::{RecommendedWatcher, RecursiveMode, Watcher, Event};

static FS_WATCHERS: LazyLock<Mutex<HashMap<u64, RecommendedWatcher>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static WATCHER_ID: AtomicU64 = AtomicU64::new(1);

fn do_watch(args: Vec<Value>) -> StdlibResult {
    let path = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("fs.watch: expected path string".into()),
    };
    // Create channel-based watcher
    let (tx, rx) = std::sync::mpsc::channel::<notify::Result<Event>>();
    let mut watcher = notify::recommended_watcher(tx)
        .map_err(|e| format!("fs.watch: {e}"))?;
    watcher.watch(Path::new(&path), RecursiveMode::Recursive)
        .map_err(|e| format!("fs.watch: {e}"))?;

    let id = WATCHER_ID.fetch_add(1, Ordering::Relaxed);
    FS_WATCHERS.lock().unwrap().insert(id, watcher);

    Ok(Value::Struct {
        name: "FsWatcher".to_string(),
        fields: vec![
            ("_id".to_string(), Value::Int(id as i128)),
            ("path".to_string(), Value::String(path)),
        ],
    })
}
```

### Anti-Patterns to Avoid
- **Hand-rolling HTML parser:** Use scraper (Servo's html5ever). HTML parsing has hundreds of edge cases.
- **Blocking fs.watch in main thread:** Watcher must run in background thread with channel-based event delivery.
- **Unbounded document storage:** HTML_DOCS map must have cleanup mechanism (drop on Document going out of scope or explicit close).
- **Workspace lockfile per-member:** Single shared lockfile at workspace root, never per-member.
- **Registry without auth:** Even v1 registry needs API token authentication for publish.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| HTML parsing | Custom tokenizer | scraper (html5ever) | HTML5 spec has 12 parser states, 80+ named character references |
| CSS selectors | Regex-based matching | scraper (selectors crate) | CSS4 selectors have combinators, pseudo-classes, specificity |
| File watching | Poll-based loop | notify 8.x | Platform-specific APIs (inotify, FSEvents, ReadDirectoryChangesW) |
| io_uring interface | Raw syscalls | io-uring crate | Ring buffer management, SQE/CQE lifecycle, memory ordering |
| ML-DSA crypto | Custom lattice math | ml-dsa crate | FIPS 204 compliance, constant-time operations, parameter sets |
| HTTP server | Raw TcpListener for registry | axum | Routing, JSON handling, middleware, error handling |
| Semver in workspace | Custom version comparison | semver crate (already dep) | Pre-release ordering, build metadata, range intersection |

**Key insight:** Every stdlib extension maps to a mature Rust crate. The implementation work is in the dispatch/bridge layer, not the underlying functionality.

## Common Pitfalls

### Pitfall 1: Workspace Member Discovery with Globs
**What goes wrong:** Glob patterns like `crates/*` may match non-package directories (e.g., `crates/.git`, `crates/target`)
**Why it happens:** Naive glob expansion without filtering
**How to avoid:** After glob expansion, verify each path contains a `tallow.toml` with `[package]` section
**Warning signs:** Tests pass with explicit members but fail with glob patterns

### Pitfall 2: Circular Dependencies in Workspaces
**What goes wrong:** Member A depends on B, B depends on A. PubGrub resolver can handle this but lockfile generation loops.
**Why it happens:** Workspace members can reference each other via path dependencies
**How to avoid:** Detect cycles during workspace resolution before invoking PubGrub. Path dependencies within workspace use source directly, not resolved versions.
**Warning signs:** Infinite loop or stack overflow during resolution

### Pitfall 3: HTML Document Memory Leaks
**What goes wrong:** Parsed HTML documents stored in global HashMap never freed
**Why it happens:** No automatic cleanup when Tallow Document value goes out of scope
**How to avoid:** Implement a `close()` method and/or reference counting. Add a `drop_document(id)` call when interpreter drops the Value.
**Warning signs:** Memory usage grows linearly with number of parsed documents

### Pitfall 4: fs.watch Platform Differences
**What goes wrong:** Events arrive differently on Windows (ReadDirectoryChangesW) vs Linux (inotify) vs macOS (FSEvents)
**Why it happens:** Each OS has different notification granularity and timing
**How to avoid:** Use notify's `RecommendedWatcher` which normalizes events. Test on all platforms. Don't rely on exact event ordering.
**Warning signs:** Tests pass on Linux but fail on Windows

### Pitfall 5: Legal Composition Ambiguity
**What goes wrong:** Two deps require different legal bases (one needs `.consent`, another needs `.public_data`). What does the caller need?
**Why it happens:** Legal requirements don't have a simple union/intersection semantic
**How to avoid:** Composition rule = union (caller must satisfy ALL required bases from transitive deps). If dep A needs `.consent` and dep B needs `.public_data`, caller needs BOTH.
**Warning signs:** Users confused why they need `.consent` when they think they're only using public data

### Pitfall 6: Registry Authentication Tokens
**What goes wrong:** Tokens stored in plaintext, or token not sent with publish requests
**Why it happens:** MVP skips auth
**How to avoid:** Store tokens in `~/.tallow/credentials.toml` (NOT in project directory). Send as `Authorization: Bearer` header.
**Warning signs:** Anyone can publish packages to the registry

### Pitfall 7: io_uring Feature Gate Compilation
**What goes wrong:** Code using io-uring fails to compile on Windows/macOS
**Why it happens:** io-uring crate has Linux-only syscalls
**How to avoid:** All io_uring code behind `#[cfg(feature = "io-uring-backend")]` AND `#[cfg(target_os = "linux")]`. Provide fallback to std::fs for other platforms.
**Warning signs:** CI fails on Windows

## Code Examples

### ML-DSA Signing and Verification
```rust
// Source: ml-dsa crate docs (FIPS 204)
use ml_dsa::{MlDsa65, KeyGen, Signer, Verifier};

// Key generation
fn crypto_mldsa_keygen() -> StdlibResult {
    let (signing_key, verifying_key) = MlDsa65::key_gen(&mut rand::rng());
    Ok(Value::Struct {
        name: "MlDsaKeyPair".to_string(),
        fields: vec![
            ("signing_key".to_string(), Value::Bytes(signing_key.to_bytes().to_vec())),
            ("verifying_key".to_string(), Value::Bytes(verifying_key.to_bytes().to_vec())),
        ],
    })
}

// Signing
fn crypto_mldsa_sign(args: &[Value]) -> StdlibResult {
    let sk_bytes = get_bytes_arg(args, 0)?;
    let message = get_bytes_arg(args, 1)?;
    let signing_key = MlDsa65::signing_key_from_bytes(&sk_bytes)?;
    let signature = signing_key.sign(&message);
    Ok(Value::Bytes(signature.to_bytes().to_vec()))
}

// Verification
fn crypto_mldsa_verify(args: &[Value]) -> StdlibResult {
    let vk_bytes = get_bytes_arg(args, 0)?;
    let message = get_bytes_arg(args, 1)?;
    let sig_bytes = get_bytes_arg(args, 2)?;
    let verifying_key = MlDsa65::verifying_key_from_bytes(&vk_bytes)?;
    let signature = MlDsa65::signature_from_bytes(&sig_bytes)?;
    let valid = verifying_key.verify(&message, &signature).is_ok();
    Ok(Value::Bool(valid))
}
```

### Workspace Resolution
```rust
// In workspace.rs
use glob::glob;

pub struct Workspace {
    pub root: PathBuf,
    pub members: Vec<WorkspaceMember>,
    pub lockfile: Lockfile,
}

pub struct WorkspaceMember {
    pub path: PathBuf,
    pub manifest: Manifest,
}

pub fn discover_workspace(root: &Path) -> Result<Workspace> {
    let root_manifest = parse_manifest_file(&root.join("tallow.toml"))?;
    let ws = root_manifest.workspace
        .ok_or_else(|| anyhow!("no [workspace] section in root tallow.toml"))?;

    let mut members = Vec::new();
    for pattern in &ws.members {
        let full_pattern = root.join(pattern).to_string_lossy().to_string();
        for entry in glob(&full_pattern)? {
            let path = entry?;
            let toml_path = path.join("tallow.toml");
            if toml_path.exists() {
                let manifest = parse_manifest_file(&toml_path)?;
                members.push(WorkspaceMember { path, manifest });
            }
        }
    }

    // Resolve all members together with shared lockfile
    let lockfile_path = root.join("tallow.lock");
    let lockfile = if lockfile_path.exists() {
        read_lockfile(&lockfile_path)?
    } else {
        resolve_workspace_deps(&members, registry)?
    };

    Ok(Workspace { root: root.to_path_buf(), members, lockfile })
}
```

### net.listen() TCP Server
```rust
// In stdlib/net.rs — add TCP/UDP listen capability
use std::net::{TcpListener, UdpSocket};

static TCP_LISTENERS: LazyLock<Mutex<HashMap<u64, TcpListener>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static UDP_SOCKETS: LazyLock<Mutex<HashMap<u64, UdpSocket>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static LISTENER_ID: AtomicU64 = AtomicU64::new(1);

fn net_listen(args: Vec<Value>) -> StdlibResult {
    let addr = args.first().map(|v| v.as_string())
        .ok_or("net.listen: expected address string")?;
    let protocol = args.get(1).map(|v| v.as_string())
        .unwrap_or_else(|| "tcp".to_string());

    let id = LISTENER_ID.fetch_add(1, Ordering::Relaxed);

    match protocol.as_str() {
        "tcp" => {
            let listener = TcpListener::bind(&addr)
                .map_err(|e| format!("net.listen: {e}"))?;
            let local = listener.local_addr()
                .map_err(|e| format!("net.listen: {e}"))?;
            TCP_LISTENERS.lock().unwrap().insert(id, listener);
            Ok(Value::Struct {
                name: "TcpListener".to_string(),
                fields: vec![
                    ("_id".to_string(), Value::Int(id as i128)),
                    ("address".to_string(), Value::String(local.to_string())),
                    ("protocol".to_string(), Value::String("tcp".to_string())),
                ],
            })
        }
        "udp" => {
            let socket = UdpSocket::bind(&addr)
                .map_err(|e| format!("net.listen: {e}"))?;
            let local = socket.local_addr()
                .map_err(|e| format!("net.listen: {e}"))?;
            UDP_SOCKETS.lock().unwrap().insert(id, socket);
            Ok(Value::Struct {
                name: "UdpSocket".to_string(),
                fields: vec![
                    ("_id".to_string(), Value::Int(id as i128)),
                    ("address".to_string(), Value::String(local.to_string())),
                    ("protocol".to_string(), Value::String("udp".to_string())),
                ],
            })
        }
        _ => Err(format!("net.listen: unsupported protocol '{protocol}', use 'tcp' or 'udp'"))
    }
}
```

### Inline Script Manifest Parsing
```rust
// In script.rs
pub fn parse_inline_manifest(source: &str) -> Option<InlineManifest> {
    let mut in_block = false;
    let mut toml_lines = Vec::new();

    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed == "// /// script" {
            in_block = true;
            continue;
        }
        if trimmed == "// ///" && in_block {
            break;
        }
        if in_block {
            // Strip leading "// " prefix
            let content = trimmed.strip_prefix("// ").unwrap_or(trimmed);
            toml_lines.push(content);
        }
    }

    if toml_lines.is_empty() {
        return None;
    }

    let toml_str = toml_lines.join("\n");
    let table: toml::Table = toml_str.parse().ok()?;

    let mut deps = HashMap::new();
    if let Some(dep_list) = table.get("dependencies").and_then(|v| v.as_array()) {
        for item in dep_list {
            if let Some(s) = item.as_str() {
                // Parse "name = version" or "name = ^version"
                if let Some((name, ver)) = s.split_once(" = ") {
                    let parsed = parse_version_req(ver.trim_matches('"')).ok()?;
                    deps.insert(name.trim().to_string(), DependencySpec {
                        version_req_raw: ver.trim_matches('"').to_string(),
                        parsed,
                    });
                }
            }
        }
    }

    Some(InlineManifest { dependencies: deps })
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Ed25519 only signing | ML-DSA (FIPS 204) PQC signatures | Aug 2024 (NIST finalized) | Quantum-resistant package signing |
| Poll-based file watching | Kernel event APIs (inotify/FSEvents/RDCW) | notify 5+ (2020) | Zero-CPU idle watching |
| Custom HTML parsers | html5ever (Servo-based) | Stable since 2018 | Spec-compliant parsing |
| epoll for async I/O | io_uring (Linux 5.1+) | Maturing 2021-present | 60% throughput improvement for I/O-heavy workloads |
| Single-package projects | Workspace/monorepo support | Cargo had this since 2016 | Essential for large projects |

**Deprecated/outdated:**
- CRYSTALS-Dilithium (pre-standard name): Now standardized as ML-DSA (FIPS 204). Use `ml-dsa` crate, not `pqcrypto-dilithium`.
- notify 4.x/5.x: Use 8.x. API changed significantly (EventHandler trait, async support).

## Open Questions

1. **Registry Authentication Model**
   - What we know: Need API tokens for publish. Cargo uses `cargo login` with token stored locally.
   - What's unclear: Should we support GitHub OAuth, or simple token-based auth only for v1?
   - Recommendation: Start with simple token-based auth. Token generated server-side, stored in `~/.tallow/credentials.toml`.

2. **io_uring Scope**
   - What we know: io-uring crate provides low-level ring ops. tokio-uring provides higher-level async.
   - What's unclear: How deep should integration go? Replace all fs ops? Just read/write?
   - Recommendation: Start with read_file and write_file only. Feature-gated. Provide transparent fallback to std::fs.

3. **Interface File Format**
   - What we know: Need function signatures, struct/enum defs, legal metadata.
   - What's unclear: Should .nxi use Tallow syntax or a custom format? Should it be binary or text?
   - Recommendation: Use Tallow syntax (subset) — text-based, human-readable, parseable by existing parser with minor extensions.

4. **Legal Composition Strictness**
   - What we know: Transitive legal requirements must compose.
   - What's unclear: Should composition be advisory (warnings) or mandatory (errors)?
   - Recommendation: Mandatory errors for `personal_data` and `requires_basis`. Warnings for `jurisdictions` and `min_retention`.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust built-in `#[test]` + integration tests in `tests/` |
| Config file | Cargo.toml `[dev-dependencies]` |
| Quick run command | `cargo test --test pkg_workspace -- --test-threads=1` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test` |

### Phase Requirements to Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| PKGX-01 | Workspace discovery, shared lockfile, inter-member deps | integration | `cargo test --test pkg_workspace` | Wave 0 |
| PKGX-02 | Registry server publish/search/download | integration | `cargo test --test pkg_server` | Wave 0 |
| PKGX-03 | Legal metadata composition across deps | unit | `cargo test --lib pkg::legal_meta` | Wave 0 |
| PKGX-04 | .nxi generation and parsing | unit | `cargo test --lib pkg::interface` | Wave 0 |
| PKGX-05 | Script runner inline manifest parsing | unit | `cargo test --lib pkg::script` | Wave 0 |
| STDX-01 | fs.watch notifications | integration | `cargo test --test stdlib_fs_watch` | Wave 0 |
| STDX-02 | io_uring read/write | integration | `cargo test --test stdlib_iouring --features io-uring-backend` | Wave 0 (Linux only) |
| STDX-03 | html.parse + CSS selectors | integration | `cargo test --test stdlib_html` | Wave 0 |
| STDX-04 | ML-DSA keygen/sign/verify | unit | `cargo test --lib stdlib::crypto::test_mldsa` | Wave 0 |
| STDX-05 | net.listen TCP/UDP accept | integration | `cargo test --test stdlib_net_listen` | Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test --lib` (unit tests, ~30s)
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test` (full suite)
- **Phase gate:** Full suite green before /gsd:verify-work

### Wave 0 Gaps
- [ ] `tests/pkg_workspace.rs` -- covers PKGX-01
- [ ] `tests/pkg_server.rs` -- covers PKGX-02
- [ ] `tests/stdlib_fs_watch.rs` -- covers STDX-01
- [ ] `tests/stdlib_html.rs` -- covers STDX-03
- [ ] `tests/stdlib_net_listen.rs` -- covers STDX-05
- [ ] `src/pkg/workspace.rs` -- new module
- [ ] `src/pkg/server.rs` -- new module
- [ ] `src/pkg/interface.rs` -- new module
- [ ] `src/pkg/script.rs` -- new module
- [ ] `src/pkg/legal_meta.rs` -- new module
- [ ] `src/stdlib/html.rs` -- new module
- [ ] New Cargo.toml deps: scraper, notify, ml-dsa, axum, io-uring (optional), glob

## Sources

### Primary (HIGH confidence)
- Existing codebase: `src/pkg/manifest.rs`, `src/pkg/resolver.rs`, `src/pkg/registry.rs` -- current architecture
- Existing codebase: `src/stdlib/mod.rs`, `src/stdlib/fs.rs`, `src/stdlib/http.rs` -- dispatch patterns
- Existing codebase: `src/signing.rs` -- Ed25519 signing infrastructure
- [Cargo Workspaces Reference](https://doc.rust-lang.org/cargo/reference/workspaces.html) -- workspace manifest format
- [Cargo Registry Web API](https://doc.rust-lang.org/cargo/reference/registry-web-api.html) -- REST API endpoint specification
- [notify docs.rs](https://docs.rs/notify/latest/notify/) -- RecommendedWatcher API, EventKind, RecursiveMode
- [scraper docs.rs](https://docs.rs/scraper/latest/scraper/) -- Html::parse_document, Selector::parse, ElementRef
- [ml-dsa docs.rs](https://docs.rs/ml-dsa) -- MlDsa44/65/87, KeyGen, Signer, Verifier traits

### Secondary (MEDIUM confidence)
- [Cargo Script RFC 3424](https://rust-lang.github.io/rfcs/3424-cargo-script.html) -- inline manifest in comments pattern
- [PEP 723](https://peps.python.org/pep-0723/) -- inline script metadata design (adapted for Tallow syntax)
- [io-uring crate](https://crates.io/crates/io-uring) -- version 0.7, Linux-only ring buffer interface
- [crates.io source](https://github.com/rust-lang/crates.io) -- registry server architecture reference

### Tertiary (LOW confidence)
- ML-DSA crate API exact method signatures -- docs verified the trait names but exact `from_bytes` constructors need validation during implementation
- io_uring performance claims (60% improvement) -- from tokio blog, real-world results vary

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- all crates verified via crates.io/docs.rs, versions confirmed
- Architecture: HIGH -- builds directly on existing src/pkg/ and src/stdlib/ patterns proven across 17 phases
- Pitfalls: MEDIUM -- fs.watch platform differences and legal composition semantics need runtime validation
- ML-DSA API: MEDIUM -- trait names confirmed, exact byte serialization methods need impl-time verification

**Research date:** 2026-03-06
**Valid until:** 2026-04-06 (30 days -- stable domain, mature crates)
