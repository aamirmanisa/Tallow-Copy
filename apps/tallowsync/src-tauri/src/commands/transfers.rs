use serde::Serialize;
use specta::Type;
use std::sync::Mutex;
use std::collections::HashMap;
use std::time::Instant;

/// Global transfer state — tracks all active/completed transfers.
static TRANSFERS: std::sync::LazyLock<Mutex<TransferManager>> =
    std::sync::LazyLock::new(|| Mutex::new(TransferManager::new()));

#[derive(Serialize, Clone, Type)]
pub struct TransferInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub transfer_type: String, // "sync" | "copy" | "quic" | "cloud" | "block"
    pub status: String,        // "active" | "queued" | "done" | "error" | "paused"
    pub progress: f64,         // 0.0 - 100.0
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub speed_bps: u64,
    pub files_done: u32,
    pub files_total: u32,
    pub current_file: String,
    pub elapsed_ms: u64,
    pub error: Option<String>,
    pub started_at: u64,       // unix timestamp ms
}

struct TransferState {
    info: TransferInfo,
    start_time: Instant,
}

struct TransferManager {
    transfers: HashMap<String, TransferState>,
    counter: u64,
}

impl TransferManager {
    fn new() -> Self {
        Self {
            transfers: HashMap::new(),
            counter: 0,
        }
    }

    fn create(&mut self, name: String, description: String, transfer_type: String, bytes_total: u64, files_total: u32) -> String {
        self.counter += 1;
        let id = format!("xfer-{}", self.counter);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;

        let info = TransferInfo {
            id: id.clone(),
            name,
            description,
            transfer_type,
            status: "active".to_string(),
            progress: 0.0,
            bytes_done: 0,
            bytes_total,
            speed_bps: 0,
            files_done: 0,
            files_total,
            current_file: String::new(),
            elapsed_ms: 0,
            error: None,
            started_at: now,
        };

        self.transfers.insert(id.clone(), TransferState {
            info,
            start_time: Instant::now(),
        });

        id
    }

    fn update(&mut self, id: &str, bytes_done: u64, files_done: u32, current_file: String) {
        if let Some(state) = self.transfers.get_mut(id) {
            let elapsed = state.start_time.elapsed();
            let elapsed_ms = elapsed.as_millis() as u64;
            let speed = if elapsed_ms > 0 {
                (bytes_done as f64 / elapsed_ms as f64 * 1000.0) as u64
            } else { 0 };
            let progress = if state.info.bytes_total > 0 {
                (bytes_done as f64 / state.info.bytes_total as f64) * 100.0
            } else { 0.0 };

            state.info.bytes_done = bytes_done;
            state.info.files_done = files_done;
            state.info.current_file = current_file;
            state.info.elapsed_ms = elapsed_ms;
            state.info.speed_bps = speed;
            state.info.progress = progress;
        }
    }

    fn complete(&mut self, id: &str) {
        if let Some(state) = self.transfers.get_mut(id) {
            state.info.status = "done".to_string();
            state.info.progress = 100.0;
            state.info.elapsed_ms = state.start_time.elapsed().as_millis() as u64;
        }
    }

    fn fail(&mut self, id: &str, error: String) {
        if let Some(state) = self.transfers.get_mut(id) {
            state.info.status = "error".to_string();
            state.info.error = Some(error);
            state.info.elapsed_ms = state.start_time.elapsed().as_millis() as u64;
        }
    }

    fn remove(&mut self, id: &str) {
        self.transfers.remove(id);
    }

    fn list(&self) -> Vec<TransferInfo> {
        let mut list: Vec<_> = self.transfers.values().map(|s| s.info.clone()).collect();
        list.sort_by(|a, b| b.started_at.cmp(&a.started_at));
        list
    }
}

// ── Tauri Commands ────────────────────────────────────────────

#[tauri::command]
#[specta::specta]
pub async fn transfer_create(
    name: String,
    description: String,
    transfer_type: String,
    bytes_total: u64,
    files_total: u32,
) -> Result<String, String> {
    let mut mgr = TRANSFERS.lock().map_err(|e| e.to_string())?;
    Ok(mgr.create(name, description, transfer_type, bytes_total, files_total))
}

#[tauri::command]
#[specta::specta]
pub async fn transfer_update(
    id: String,
    bytes_done: u64,
    files_done: u32,
    current_file: String,
) -> Result<(), String> {
    let mut mgr = TRANSFERS.lock().map_err(|e| e.to_string())?;
    mgr.update(&id, bytes_done, files_done, current_file);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn transfer_complete(id: String) -> Result<(), String> {
    let mut mgr = TRANSFERS.lock().map_err(|e| e.to_string())?;
    mgr.complete(&id);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn transfer_fail(id: String, error: String) -> Result<(), String> {
    let mut mgr = TRANSFERS.lock().map_err(|e| e.to_string())?;
    mgr.fail(&id, error);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn transfer_remove(id: String) -> Result<(), String> {
    let mut mgr = TRANSFERS.lock().map_err(|e| e.to_string())?;
    mgr.remove(&id);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn transfer_list() -> Result<Vec<TransferInfo>, String> {
    let mgr = TRANSFERS.lock().map_err(|e| e.to_string())?;
    Ok(mgr.list())
}

#[tauri::command]
#[specta::specta]
pub async fn transfer_clear_done() -> Result<u32, String> {
    let mut mgr = TRANSFERS.lock().map_err(|e| e.to_string())?;
    let done_ids: Vec<String> = mgr.transfers.iter()
        .filter(|(_, s)| s.info.status == "done" || s.info.status == "error")
        .map(|(id, _)| id.clone())
        .collect();
    let count = done_ids.len() as u32;
    for id in done_ids {
        mgr.transfers.remove(&id);
    }
    Ok(count)
}
