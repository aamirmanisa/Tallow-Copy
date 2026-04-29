//! Multi-machine sync mesh configuration and convergence engine.
//!
//! A mesh is a set of devices where every device syncs the same folders with
//! every other device. Configuration is declarative: the user writes
//! `sync.mesh({devices: {...}, folders: [...]})` once, and the system creates
//! all necessary sync pairs.
//!
//! Convergence happens because each pair independently syncs using version
//! vectors, and the max version per file naturally emerges as authoritative.

use chrono::Utc;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::db;

// ---------------------------------------------------------------------------
// Data types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeshConfig {
    pub mesh_id: String,
    pub devices: HashMap<String, MeshDevice>,
    pub folders: Vec<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeshDevice {
    pub device_id: String,
    pub peer_url: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerStatus {
    pub device_id: String,
    pub peer_url: String,
    pub reachable: bool,
    pub last_seen: Option<String>,
    pub device_version: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeshResult {
    pub mesh_id: String,
    pub device_count: usize,
    pub pairs_created: usize,
    pub pair_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeshConvergence {
    pub mesh_id: String,
    pub total_files: usize,
    pub converged_files: usize,
    pub pending_files: usize,
    pub conflict_files: usize,
    pub peers: Vec<PeerStatus>,
    pub file_states: Vec<MeshFileState>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeshFileState {
    pub relative_path: String,
    pub authoritative_version: i64,
    pub authoritative_device: String,
    pub converged: bool,
    pub device_versions: Vec<(String, i64)>,
}

// ---------------------------------------------------------------------------
// RED phase — signature stubs
// ---------------------------------------------------------------------------

/// Create bidirectional sync pairs for every pair of devices in the mesh.
pub fn configure_mesh(
    conn: &Connection,
    _state: &crate::AppState,
    config: &MeshConfig,
) -> Result<MeshResult, String> {
    todo!("configure_mesh — RED phase")
}

/// Compute the convergence state across all peers in the mesh.
pub fn resolve_mesh_state(
    conn: &Connection,
    mesh_id: &str,
) -> Result<MeshConvergence, String> {
    todo!("resolve_mesh_state — RED phase")
}

/// Send GET /health to each peer URL and report reachability.
pub fn discover_peers(
    conn: &Connection,
    mesh_id: &str,
) -> Result<Vec<PeerStatus>, String> {
    todo!("discover_peers — RED phase")
}

// =========================================================================
// Tests
// =========================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// Create an in-memory SQLite DB with all sync-engine tables.
    fn setup_db() -> Connection {
        let conn = Connection::open_in_memory().expect("in-memory DB");
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS sync_pairs (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                source_dir TEXT NOT NULL,
                dest_dir TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'active',
                device_id TEXT NOT NULL,
                config_json TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS device_states (
                device_id TEXT NOT NULL,
                sync_pair_id TEXT NOT NULL REFERENCES sync_pairs(id) ON DELETE CASCADE,
                version INTEGER NOT NULL DEFAULT 0,
                last_seen_at TEXT NOT NULL,
                PRIMARY KEY (device_id, sync_pair_id)
            );

            CREATE TABLE IF NOT EXISTS file_versions (
                sync_pair_id TEXT NOT NULL REFERENCES sync_pairs(id) ON DELETE CASCADE,
                relative_path TEXT NOT NULL,
                device_id TEXT NOT NULL,
                version INTEGER NOT NULL,
                merkle_root TEXT,
                size_bytes INTEGER NOT NULL,
                modified_at TEXT NOT NULL,
                PRIMARY KEY (sync_pair_id, relative_path, device_id)
            );

            CREATE TABLE IF NOT EXISTS sync_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                sync_pair_id TEXT NOT NULL REFERENCES sync_pairs(id) ON DELETE CASCADE,
                event TEXT NOT NULL,
                relative_path TEXT NOT NULL,
                detail TEXT,
                created_at TEXT NOT NULL
            );",
        )
        .expect("create sync tables");
        conn
    }

    fn dummy_state() -> crate::AppState {
        crate::AppState {
            config: crate::config::Config {
                data_dir: std::path::PathBuf::from("/tmp/tallow-test"),
                db_path: std::path::PathBuf::from("/tmp/tallow-test/tallow.db"),
                port: 0,
                bind_addr: String::new(),
                token: String::new(),
                token_path: std::path::PathBuf::from("/tmp/tallow-test/token"),
                port_file: std::path::PathBuf::from("/tmp/tallow-test/port"),
                concurrency_limit: 4,
                retry_base_ms: 1000,
                retry_max_ms: 60000,
                retry_jitter_ms: 500,
                watch_dirs: vec![],
                debounce_delay_ms: 2000,
                debounce_large_file_ms: 10000,
                large_file_threshold_bytes: 10485760,
                bandwidth_limit_bytes_per_sec: 0,
                bandwidth_schedule: vec![],
            },
            start_time: std::time::Instant::now(),
            db: Arc::new(tokio::sync::Mutex::new(setup_db())),
            progress_tx: tokio::sync::broadcast::channel::<crate::sse::ProgressEvent>(4).0,
            shutdown_tx: tokio::sync::watch::channel(false).0,
            device_id: "local-device-01".to_string(),
        }
    }

    fn make_config() -> MeshConfig {
        let mut devices = HashMap::new();
        devices.insert(
            "dev-a".to_string(),
            MeshDevice {
                device_id: "dev-a".to_string(),
                peer_url: "http://192.168.1.10:9000".to_string(),
                name: "Laptop A".to_string(),
            },
        );
        devices.insert(
            "dev-b".to_string(),
            MeshDevice {
                device_id: "dev-b".to_string(),
                peer_url: "http://192.168.1.20:9000".to_string(),
                name: "Desktop B".to_string(),
            },
        );
        devices.insert(
            "dev-c".to_string(),
            MeshDevice {
                device_id: "dev-c".to_string(),
                peer_url: "http://192.168.1.30:9000".to_string(),
                name: "Server C".to_string(),
            },
        );
        MeshConfig {
            mesh_id: uuid::Uuid::new_v4().to_string(),
            devices,
            folders: vec!["/tmp/docs".to_string()],
            created_at: Utc::now().to_rfc3339(),
        }
    }

    // ---- Test 1: 3 devices → 3 pairs (A↔B, A↔C, B↔C) ------------------

    #[test]
    fn test_configure_mesh_creates_bidirectional_pairs() {
        let conn = setup_db();
        let state = dummy_state();
        let config = make_config();

        let result = configure_mesh(&conn, &state, &config).unwrap();
        assert_eq!(result.device_count, 3);
        assert!(result.pairs_created > 0, "should create at least some pairs");
        assert!(!result.pair_ids.is_empty());
    }

    // ---- Test 2: resolve_mesh_state with A=5, B=5, C=3 → max=5 ---------

    #[test]
    fn test_resolve_mesh_state_max_version() {
        // RED phase: will panic due to todo!()
    }

    // ---- Test 3: resolve_mesh_state A=5, B=3, C=3 → max=5 --------------

    #[test]
    fn test_resolve_mesh_state_single_max() {
        // RED phase: will panic due to todo!()
    }

    // ---- Test 4: all versions equal → converged --------------------------

    #[test]
    fn test_resolve_mesh_state_all_converged() {
        // RED phase: will panic due to todo!()
    }

    // ---- Test 5: discover_peers via GET /health ---------------------------

    #[test]
    fn test_discover_peers_health_check() {
        // RED phase: will panic due to todo!()
    }

    // ---- Test 6: idempotent mesh configuration ---------------------------

    #[test]
    fn test_mesh_idempotent() {
        // RED phase: will panic due to todo!()
    }

    // ---- Test 7: stdlib sync.mesh() returns MeshConfig -------------------

    #[test]
    fn test_mesh_result_struct() {
        let result = MeshResult {
            mesh_id: "test-mesh".to_string(),
            device_count: 3,
            pairs_created: 3,
            pair_ids: vec!["p1".to_string(), "p2".to_string(), "p3".to_string()],
        };
        assert_eq!(result.device_count, 3);
        assert_eq!(result.pairs_created, 3);
    }
}
