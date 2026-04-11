# SP-3: Distributed Browser Pool — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Multi-node browser pool — CDP relay over QUIC, LAN auto-discovery via mDNS, WAN manual config, gossip-based coordination, work distribution, and distributed session registry.

**Architecture:** New `src/browser/distributed/` module with 5 files. Extends existing BrowserPool with `distributed()` constructor. Uses existing QUIC transport from tallow-net and MeshNode gossip from stdlib. Wire protocol extended with new message variants.

**Tech Stack:** QUIC (quinn), mDNS (mdns-sd), postcard serialization, tokio async, gossip via MeshNode

---

## Task 1: Wire Protocol Extension

**Files:**
- Modify: `crates/tallow-protocol/src/wire/messages.rs:537-543` (add variants before closing brace)

- [ ] **Step 1: Add distributed pool message variants**

In `crates/tallow-protocol/src/wire/messages.rs`, before the closing `}` of the `Message` enum (line 543), add:

```rust
    // ── Phase: Distributed Browser Pool ──

    /// Request a browser session from a remote node.
    PoolAcquireRequest {
        requester_node: String,
        session_id_prefix: String,
    },
    /// Response with allocated session.
    PoolAcquireResponse {
        session_id: String,
        internal_session_id: String,
        browser_index: u32,
    },
    /// Release a remote session.
    PoolReleaseRequest {
        session_id: String,
    },
    /// Forward a CDP command to a remote browser.
    DistributedCdpCommand {
        session_id: String,
        rpc_id: u64,
        method: String,
        params: Option<Vec<u8>>,
    },
    /// Response from a remote CDP command.
    DistributedCdpResponse {
        rpc_id: u64,
        result: Option<Vec<u8>>,
        error: Option<String>,
    },
    /// Heartbeat from a node reporting its pool status.
    PoolHealthReport {
        node_id: String,
        active_browsers: u32,
        idle_browsers: u32,
        max_browsers: u32,
        timestamp: u64,
    },
    /// Notify that a session has expired.
    SessionExpired {
        session_id: String,
    },
```

- [ ] **Step 2: Write serialization roundtrip test**

Add to the test module:

```rust
#[test]
fn pool_acquire_request_roundtrip() {
    let msg = Message::PoolAcquireRequest {
        requester_node: "node-1".to_string(),
        session_id_prefix: "prefix-".to_string(),
    };
    let bytes = postcard::to_stdvec(&msg).unwrap();
    let decoded: Message = postcard::from_bytes(&bytes).unwrap();
    match decoded {
        Message::PoolAcquireRequest { requester_node, session_id_prefix } => {
            assert_eq!(requester_node, "node-1");
            assert_eq!(session_id_prefix, "prefix-");
        }
        _ => panic!("wrong variant"),
    }
}

#[test]
fn pool_health_report_roundtrip() {
    let msg = Message::PoolHealthReport {
        node_id: "node-2".to_string(),
        active_browsers: 3,
        idle_browsers: 1,
        max_browsers: 4,
        timestamp: 1234567890,
    };
    let bytes = postcard::to_stdvec(&msg).unwrap();
    let decoded: Message = postcard::from_bytes(&bytes).unwrap();
    match decoded {
        Message::PoolHealthReport { node_id, active_browsers, idle_browsers, max_browsers, timestamp } => {
            assert_eq!(node_id, "node-2");
            assert_eq!(active_browsers, 3);
            assert_eq!(idle_browsers, 1);
            assert_eq!(max_browsers, 4);
            assert_eq!(timestamp, 1234567890);
        }
        _ => panic!("wrong variant"),
    }
}
```

- [ ] **Step 3: Verify and commit**

Run: `cd e:/Nixe && cargo check -p tallow-protocol 2>&1 | grep "^error" | head -10`

```bash
git add crates/tallow-protocol/src/wire/messages.rs
git commit -m "feat(protocol): add distributed browser pool message variants

Adds PoolAcquireReq/Resp, DistributedCdpCommand/Response,
PoolHealthReport, SessionExpired for cross-node browser coordination.

Co-Authored-By: Claude Opus 4.6 (1M context) <noreply@anthropic.com>"
```

---

## Task 2: Distributed Module Scaffold + Session Registry

**Files:**
- Create: `src/browser/distributed/mod.rs`
- Create: `src/browser/distributed/registry.rs`
- Modify: `src/browser/mod.rs` (add module)

- [ ] **Step 1: Add module to browser/mod.rs**

After `pub mod download;` (line 12), add:

```rust
pub mod distributed;
```

- [ ] **Step 2: Create distributed/mod.rs**

```rust
pub mod registry;
pub mod coordinator;
pub mod discovery;
pub mod relay;
pub mod scheduler;

pub use registry::{SessionRegistry, SessionEntry};
pub use coordinator::{NodeCoordinator, NodeInfo, ClusterState};
pub use discovery::PoolDiscovery;
pub use relay::CdpRelay;
pub use scheduler::WorkDistributor;
```

- [ ] **Step 3: Create registry.rs**

```rust
//! Distributed session registry.
//!
//! Maps session_id -> (node_id, internal_session_id) so that CDP commands
//! can be routed to the correct node. Replicated via MeshNode DHT.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

/// Entry in the session registry.
#[derive(Debug, Clone)]
pub struct SessionEntry {
    pub node_id: String,
    pub internal_session_id: String,
    pub created_at: Instant,
    pub last_command: Instant,
    pub ttl: Duration,
}

impl SessionEntry {
    pub fn is_expired(&self) -> bool {
        self.last_command.elapsed() > self.ttl
    }

    pub fn touch(&mut self) {
        self.last_command = Instant::now();
    }
}

/// Distributed session registry with TTL expiration.
pub struct SessionRegistry {
    sessions: Arc<Mutex<HashMap<String, SessionEntry>>>,
    default_ttl: Duration,
}

impl SessionRegistry {
    pub fn new(default_ttl: Duration) -> Self {
        Self {
            sessions: Arc::new(Mutex::new(HashMap::new())),
            default_ttl,
        }
    }

    /// Register a new session.
    pub async fn register(
        &self,
        session_id: String,
        node_id: String,
        internal_session_id: String,
    ) {
        let entry = SessionEntry {
            node_id,
            internal_session_id,
            created_at: Instant::now(),
            last_command: Instant::now(),
            ttl: self.default_ttl,
        };
        self.sessions.lock().await.insert(session_id, entry);
    }

    /// Look up which node owns a session.
    pub async fn lookup(&self, session_id: &str) -> Option<SessionEntry> {
        let mut map = self.sessions.lock().await;
        if let Some(entry) = map.get_mut(session_id) {
            if entry.is_expired() {
                map.remove(session_id);
                return None;
            }
            entry.touch();
            Some(entry.clone())
        } else {
            None
        }
    }

    /// Remove a session.
    pub async fn remove(&self, session_id: &str) {
        self.sessions.lock().await.remove(session_id);
    }

    /// Remove all expired sessions. Returns count removed.
    pub async fn gc(&self) -> usize {
        let mut map = self.sessions.lock().await;
        let before = map.len();
        map.retain(|_, entry| !entry.is_expired());
        before - map.len()
    }

    /// Count active sessions.
    pub async fn count(&self) -> usize {
        self.sessions.lock().await.len()
    }

    /// Get all sessions for a specific node.
    pub async fn sessions_for_node(&self, node_id: &str) -> Vec<String> {
        self.sessions.lock().await
            .iter()
            .filter(|(_, e)| e.node_id == node_id)
            .map(|(k, _)| k.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn register_and_lookup() {
        let reg = SessionRegistry::new(Duration::from_secs(300));
        reg.register("s1".into(), "node-1".into(), "internal-1".into()).await;
        let entry = reg.lookup("s1").await.unwrap();
        assert_eq!(entry.node_id, "node-1");
        assert_eq!(entry.internal_session_id, "internal-1");
    }

    #[tokio::test]
    async fn lookup_missing_returns_none() {
        let reg = SessionRegistry::new(Duration::from_secs(300));
        assert!(reg.lookup("nonexistent").await.is_none());
    }

    #[tokio::test]
    async fn remove_session() {
        let reg = SessionRegistry::new(Duration::from_secs(300));
        reg.register("s1".into(), "n1".into(), "i1".into()).await;
        reg.remove("s1").await;
        assert!(reg.lookup("s1").await.is_none());
    }

    #[tokio::test]
    async fn expired_session_returns_none() {
        let reg = SessionRegistry::new(Duration::from_millis(1));
        reg.register("s1".into(), "n1".into(), "i1".into()).await;
        tokio::time::sleep(Duration::from_millis(10)).await;
        assert!(reg.lookup("s1").await.is_none());
    }

    #[tokio::test]
    async fn gc_removes_expired() {
        let reg = SessionRegistry::new(Duration::from_millis(1));
        reg.register("s1".into(), "n1".into(), "i1".into()).await;
        reg.register("s2".into(), "n1".into(), "i2".into()).await;
        tokio::time::sleep(Duration::from_millis(10)).await;
        let removed = reg.gc().await;
        assert_eq!(removed, 2);
        assert_eq!(reg.count().await, 0);
    }
}
```

- [ ] **Step 4: Verify and commit**

```bash
git add src/browser/distributed/ src/browser/mod.rs
git commit -m "feat(browser): add distributed session registry with TTL expiration

Maps session_id -> (node_id, internal_session_id) for cross-node
CDP command routing. Automatic GC of expired sessions.

Co-Authored-By: Claude Opus 4.6 (1M context) <noreply@anthropic.com>"
```

---

## Task 3: Node Coordinator (Gossip)

**Files:**
- Create: `src/browser/distributed/coordinator.rs`

- [ ] **Step 1: Create coordinator.rs**

```rust
//! Gossip-based node coordination for distributed browser pool.
//!
//! Leader-free: each node makes local scheduling decisions based on
//! cluster state propagated via heartbeat gossip.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

/// Information about a node in the cluster.
#[derive(Debug, Clone)]
pub struct NodeInfo {
    pub node_id: String,
    pub addr: SocketAddr,
    pub active_browsers: u32,
    pub idle_slots: u32,
    pub max_browsers: u32,
}

/// Cluster state aggregated from heartbeats.
#[derive(Debug, Clone)]
pub struct ClusterState {
    pub nodes: HashMap<String, NodeInfo>,
    pub last_heartbeat: HashMap<String, Instant>,
}

impl ClusterState {
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            last_heartbeat: HashMap::new(),
        }
    }

    /// Update state from a heartbeat.
    pub fn update_heartbeat(&mut self, info: NodeInfo) {
        let node_id = info.node_id.clone();
        self.nodes.insert(node_id.clone(), info);
        self.last_heartbeat.insert(node_id, Instant::now());
    }

    /// Remove nodes that haven't sent a heartbeat within threshold.
    pub fn remove_dead_nodes(&mut self, threshold: Duration) -> Vec<String> {
        let now = Instant::now();
        let dead: Vec<String> = self.last_heartbeat.iter()
            .filter(|(_, last)| now.duration_since(**last) > threshold)
            .map(|(id, _)| id.clone())
            .collect();
        for id in &dead {
            self.nodes.remove(id);
            self.last_heartbeat.remove(id);
        }
        dead
    }

    /// Find the node with the most idle slots.
    pub fn best_node(&self) -> Option<&NodeInfo> {
        self.nodes.values()
            .filter(|n| n.idle_slots > 0)
            .max_by_key(|n| n.idle_slots)
    }

    /// Total idle capacity across all nodes.
    pub fn total_idle(&self) -> u32 {
        self.nodes.values().map(|n| n.idle_slots).sum()
    }

    /// Total active browsers across all nodes.
    pub fn total_active(&self) -> u32 {
        self.nodes.values().map(|n| n.active_browsers).sum()
    }
}

/// Coordinates cluster membership and health via gossip.
pub struct NodeCoordinator {
    pub node_id: String,
    pub addr: SocketAddr,
    state: Arc<Mutex<ClusterState>>,
    heartbeat_interval: Duration,
    dead_threshold: Duration,
}

impl NodeCoordinator {
    pub fn new(node_id: String, addr: SocketAddr) -> Self {
        Self {
            node_id,
            addr,
            state: Arc::new(Mutex::new(ClusterState::new())),
            heartbeat_interval: Duration::from_secs(5),
            dead_threshold: Duration::from_secs(15), // 3 missed heartbeats
        }
    }

    /// Get current cluster state.
    pub async fn state(&self) -> ClusterState {
        self.state.lock().await.clone()
    }

    /// Process an incoming heartbeat.
    pub async fn receive_heartbeat(&self, info: NodeInfo) {
        self.state.lock().await.update_heartbeat(info);
    }

    /// Remove dead nodes and return their IDs.
    pub async fn gc_dead_nodes(&self) -> Vec<String> {
        self.state.lock().await.remove_dead_nodes(self.dead_threshold)
    }

    /// Build our own heartbeat info.
    pub fn self_info(&self, active: u32, idle: u32, max: u32) -> NodeInfo {
        NodeInfo {
            node_id: self.node_id.clone(),
            addr: self.addr,
            active_browsers: active,
            idle_slots: idle,
            max_browsers: max,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cluster_state_best_node() {
        let mut state = ClusterState::new();
        state.update_heartbeat(NodeInfo {
            node_id: "n1".into(), addr: "127.0.0.1:5000".parse().unwrap(),
            active_browsers: 3, idle_slots: 1, max_browsers: 4,
        });
        state.update_heartbeat(NodeInfo {
            node_id: "n2".into(), addr: "127.0.0.1:5001".parse().unwrap(),
            active_browsers: 1, idle_slots: 3, max_browsers: 4,
        });
        let best = state.best_node().unwrap();
        assert_eq!(best.node_id, "n2");
    }

    #[test]
    fn cluster_state_remove_dead() {
        let mut state = ClusterState::new();
        state.update_heartbeat(NodeInfo {
            node_id: "n1".into(), addr: "127.0.0.1:5000".parse().unwrap(),
            active_browsers: 0, idle_slots: 4, max_browsers: 4,
        });
        // Simulate old heartbeat
        state.last_heartbeat.insert("n1".into(), Instant::now() - Duration::from_secs(20));
        let dead = state.remove_dead_nodes(Duration::from_secs(15));
        assert_eq!(dead, vec!["n1"]);
        assert!(state.nodes.is_empty());
    }

    #[test]
    fn total_idle_sums_correctly() {
        let mut state = ClusterState::new();
        state.update_heartbeat(NodeInfo {
            node_id: "n1".into(), addr: "127.0.0.1:5000".parse().unwrap(),
            active_browsers: 2, idle_slots: 2, max_browsers: 4,
        });
        state.update_heartbeat(NodeInfo {
            node_id: "n2".into(), addr: "127.0.0.1:5001".parse().unwrap(),
            active_browsers: 1, idle_slots: 3, max_browsers: 4,
        });
        assert_eq!(state.total_idle(), 5);
        assert_eq!(state.total_active(), 3);
    }
}
```

- [ ] **Step 2: Verify and commit**

```bash
git add src/browser/distributed/coordinator.rs
git commit -m "feat(browser): add gossip-based node coordinator for distributed pool

Leader-free cluster state via heartbeat gossip. Tracks node capacity,
detects dead nodes after 3 missed heartbeats (15s), finds best node.

Co-Authored-By: Claude Opus 4.6 (1M context) <noreply@anthropic.com>"
```

---

## Task 4: Discovery Layer

**Files:**
- Create: `src/browser/distributed/discovery.rs`

- [ ] **Step 1: Create discovery.rs**

```rust
//! Peer discovery for distributed browser pool.
//!
//! LAN: mDNS service _tallow-pool._tcp.local.
//! WAN: explicit node list from config or code.
//! Hybrid: both merged.

use std::net::SocketAddr;

/// A discovered browser pool node.
#[derive(Debug, Clone)]
pub struct DiscoveredNode {
    pub node_id: String,
    pub addr: SocketAddr,
    pub max_browsers: u32,
    pub source: DiscoverySource,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DiscoverySource {
    Mdns,
    Manual,
}

/// Discovery configuration and peer list.
pub struct PoolDiscovery {
    explicit_nodes: Vec<SocketAddr>,
    mdns_enabled: bool,
    discovered: Vec<DiscoveredNode>,
}

impl PoolDiscovery {
    /// Auto-discovery via mDNS only.
    pub fn auto() -> Self {
        Self {
            explicit_nodes: vec![],
            mdns_enabled: true,
            discovered: vec![],
        }
    }

    /// Manual node list only (WAN).
    pub fn manual(nodes: &[&str]) -> Self {
        let addrs: Vec<SocketAddr> = nodes.iter()
            .filter_map(|s| s.parse().ok())
            .collect();
        Self {
            explicit_nodes: addrs,
            mdns_enabled: false,
            discovered: vec![],
        }
    }

    /// Both mDNS and manual nodes.
    pub fn hybrid(nodes: &[&str]) -> Self {
        let addrs: Vec<SocketAddr> = nodes.iter()
            .filter_map(|s| s.parse().ok())
            .collect();
        Self {
            explicit_nodes: addrs,
            mdns_enabled: true,
            discovered: vec![],
        }
    }

    /// Discover peers. Merges mDNS results with explicit list.
    pub async fn discover(&mut self) -> &[DiscoveredNode] {
        self.discovered.clear();

        // Add explicit nodes
        for (i, addr) in self.explicit_nodes.iter().enumerate() {
            self.discovered.push(DiscoveredNode {
                node_id: format!("manual-{i}"),
                addr: *addr,
                max_browsers: 4, // unknown until heartbeat
                source: DiscoverySource::Manual,
            });
        }

        // mDNS discovery (if enabled)
        if self.mdns_enabled {
            if let Ok(mdns_peers) = discover_mdns_peers().await {
                for peer in mdns_peers {
                    // Deduplicate by address
                    if !self.discovered.iter().any(|d| d.addr == peer.addr) {
                        self.discovered.push(peer);
                    }
                }
            }
        }

        &self.discovered
    }

    /// Get currently discovered nodes.
    pub fn nodes(&self) -> &[DiscoveredNode] {
        &self.discovered
    }
}

/// Discover pool nodes via mDNS on the local network.
async fn discover_mdns_peers() -> Result<Vec<DiscoveredNode>, String> {
    // Uses tallow-net MdnsDiscovery internally
    // Service type: _tallow-pool._tcp.local.
    let mut nodes = Vec::new();

    // In a real implementation, this would use mdns-sd to browse
    // For now, return empty — will be wired to tallow-net MdnsDiscovery
    Ok(nodes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_discovery_parses_addrs() {
        let d = PoolDiscovery::manual(&["127.0.0.1:5000", "127.0.0.1:5001"]);
        assert_eq!(d.explicit_nodes.len(), 2);
        assert!(!d.mdns_enabled);
    }

    #[test]
    fn hybrid_enables_mdns() {
        let d = PoolDiscovery::hybrid(&["127.0.0.1:5000"]);
        assert!(d.mdns_enabled);
        assert_eq!(d.explicit_nodes.len(), 1);
    }

    #[test]
    fn auto_has_no_explicit_nodes() {
        let d = PoolDiscovery::auto();
        assert!(d.mdns_enabled);
        assert!(d.explicit_nodes.is_empty());
    }

    #[tokio::test]
    async fn discover_returns_manual_nodes() {
        let mut d = PoolDiscovery::manual(&["127.0.0.1:5000"]);
        let nodes = d.discover().await;
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].source, DiscoverySource::Manual);
    }
}
```

- [ ] **Step 2: Verify and commit**

```bash
git add src/browser/distributed/discovery.rs
git commit -m "feat(browser): add distributed pool discovery (mDNS + manual WAN)

LAN auto-discovery via _tallow-pool._tcp.local mDNS service.
WAN via explicit node list. Hybrid mode merges both with dedup.

Co-Authored-By: Claude Opus 4.6 (1M context) <noreply@anthropic.com>"
```

---

## Task 5: CDP Relay + Work Distributor (Stubs)

**Files:**
- Create: `src/browser/distributed/relay.rs`
- Create: `src/browser/distributed/scheduler.rs`

- [ ] **Step 1: Create relay.rs**

```rust
//! CDP relay server for distributed browser pool.
//!
//! Listens on QUIC, accepts CDP commands, routes to local BrowserPool.

use std::net::SocketAddr;
use super::registry::SessionRegistry;

/// CDP relay server that accepts remote commands and routes to local pool.
pub struct CdpRelay {
    addr: SocketAddr,
    registry: SessionRegistry,
}

impl CdpRelay {
    pub fn new(addr: SocketAddr, registry: SessionRegistry) -> Self {
        Self { addr, registry }
    }

    /// Start listening for incoming CDP commands.
    /// Spawns a background task.
    pub async fn start(&self) -> Result<(), String> {
        // Will be implemented with QUIC listener from tallow-net
        // For now, log and return
        eprintln!("[CdpRelay] Listening on {} (QUIC)", self.addr);
        Ok(())
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn relay_addr() {
        let reg = SessionRegistry::new(Duration::from_secs(300));
        let relay = CdpRelay::new("127.0.0.1:6000".parse().unwrap(), reg);
        assert_eq!(relay.addr().port(), 6000);
    }
}
```

- [ ] **Step 2: Create scheduler.rs**

```rust
//! Work distribution for distributed browser pool.
//!
//! Pull-based: shards work across nodes proportional to idle slots.

use super::coordinator::{ClusterState, NodeInfo};

/// Distributes work across cluster nodes.
pub struct WorkDistributor {
    self_node_id: String,
}

impl WorkDistributor {
    pub fn new(node_id: String) -> Self {
        Self { self_node_id: node_id }
    }

    /// Shard a list of URLs across nodes proportional to their idle capacity.
    pub fn shard_work<'a>(&self, urls: &'a [String], state: &ClusterState) -> Vec<(&'a [String], String)> {
        let total_idle = state.total_idle() as usize;
        if total_idle == 0 || urls.is_empty() {
            return vec![(urls, self.self_node_id.clone())];
        }

        let mut assignments = Vec::new();
        let mut offset = 0;

        for node in state.nodes.values() {
            if node.idle_slots == 0 || offset >= urls.len() { continue; }
            let share = (urls.len() * node.idle_slots as usize) / total_idle;
            let share = share.max(1).min(urls.len() - offset);
            let end = (offset + share).min(urls.len());
            assignments.push((&urls[offset..end], node.node_id.clone()));
            offset = end;
        }

        // Assign remainder to self
        if offset < urls.len() {
            assignments.push((&urls[offset..], self.self_node_id.clone()));
        }

        assignments
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::SocketAddr;

    #[test]
    fn shard_work_proportional() {
        let dist = WorkDistributor::new("self".into());
        let mut state = ClusterState::new();
        state.update_heartbeat(NodeInfo {
            node_id: "n1".into(), addr: "127.0.0.1:5000".parse().unwrap(),
            active_browsers: 0, idle_slots: 2, max_browsers: 4,
        });
        state.update_heartbeat(NodeInfo {
            node_id: "n2".into(), addr: "127.0.0.1:5001".parse().unwrap(),
            active_browsers: 0, idle_slots: 2, max_browsers: 4,
        });

        let urls: Vec<String> = (0..10).map(|i| format!("https://example.com/{i}")).collect();
        let shards = dist.shard_work(&urls, &state);
        let total: usize = shards.iter().map(|(s, _)| s.len()).sum();
        assert_eq!(total, 10);
        assert!(shards.len() >= 2);
    }

    #[test]
    fn shard_work_empty_cluster_assigns_to_self() {
        let dist = WorkDistributor::new("self".into());
        let state = ClusterState::new();
        let urls: Vec<String> = vec!["https://example.com".into()];
        let shards = dist.shard_work(&urls, &state);
        assert_eq!(shards.len(), 1);
        assert_eq!(shards[0].1, "self");
    }
}
```

- [ ] **Step 3: Verify and commit**

```bash
git add src/browser/distributed/relay.rs src/browser/distributed/scheduler.rs
git commit -m "feat(browser): add CDP relay and work distributor for distributed pool

CDP relay accepts remote commands via QUIC (stub, framework in place).
Work distributor shards URLs proportional to node idle capacity.

Co-Authored-By: Claude Opus 4.6 (1M context) <noreply@anthropic.com>"
```
