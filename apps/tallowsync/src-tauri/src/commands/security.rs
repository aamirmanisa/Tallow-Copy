use serde::{Deserialize, Serialize};
use specta::Type;

use super::{get_struct_field, value_to_string, value_to_u64};
use tallow::interp::Value;
use tallow::stdlib::transfer;

#[derive(Serialize, Clone, Type)]
pub struct FileTypeResult {
    pub detected_type: String,
    pub mime: String,
    pub is_safe: bool,
}

#[derive(Serialize, Clone, Type)]
pub struct ScanResult {
    pub clean: bool,
    pub threats: Vec<String>,
    pub files_scanned: u32,
}

#[derive(Serialize, Clone, Type)]
pub struct AuditEntry {
    pub timestamp: String,
    pub action: String,
    pub detail: String,
    pub hash: String,
}

#[derive(Serialize, Clone, Type)]
pub struct AuditChainResult {
    pub valid: bool,
    pub entries: u32,
}

#[derive(Serialize, Deserialize, Clone, Type)]
pub struct ScheduleConfig {
    pub id: String,
    pub cron: String,
    pub source: String,
    pub dest: String,
    pub mode: String,
    pub enabled: bool,
}

#[derive(Serialize, Clone, Type)]
pub struct KeyRotationStatus {
    pub key_id: String,
    pub version: u32,
    pub last_rotated: String,
    pub next_rotation: String,
    pub due: bool,
}

// ── File Type Validation ───────────────────────────────────────

#[tauri::command]
#[specta::specta]
pub async fn validate_file_type(path: String) -> Result<FileTypeResult, String> {
    tokio::task::spawn_blocking(move || {
        let result = transfer::dispatch(
            "validate_file_type",
            vec![Value::String(path)],
        )
        .ok_or("validate_file_type not available")?
        .map_err(|e| format!("Validation failed: {}", e))?;

        let detected_type = get_struct_field(&result, "detected_type")
            .map(|v| value_to_string(&v))
            .unwrap_or_else(|| "unknown".to_string());
        let mime = get_struct_field(&result, "mime")
            .map(|v| value_to_string(&v))
            .unwrap_or_else(|| "application/octet-stream".to_string());
        let is_safe = get_struct_field(&result, "safe")
            .map(|v| matches!(v, Value::Bool(true)))
            .unwrap_or(true);

        Ok(FileTypeResult {
            detected_type,
            mime,
            is_safe,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

// ── AV / YARA Scanning ────────────────────────────────────────

#[tauri::command]
#[specta::specta]
pub async fn av_scan(path: String) -> Result<ScanResult, String> {
    tokio::task::spawn_blocking(move || {
        let result = transfer::dispatch(
            "av_scan",
            vec![Value::String(path)],
        )
        .ok_or("av_scan not available")?
        .map_err(|e| format!("AV scan failed: {}", e))?;

        let clean = get_struct_field(&result, "clean")
            .map(|v| matches!(v, Value::Bool(true)))
            .unwrap_or(true);
        let files_scanned = 1u32; // av_scan scans one path at a time

        let mut threats = Vec::new();
        // stdlib returns "threat" as a single string, not an array
        if let Some(threat) = get_struct_field(&result, "threat") {
            let threat_str = value_to_string(&threat);
            if threat_str != "none" && !threat_str.is_empty() {
                threats.push(threat_str);
            }
        }

        Ok(ScanResult {
            clean,
            threats,
            files_scanned,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

// ── Audit Trail ───────────────────────────────────────────────

#[tauri::command]
#[specta::specta]
pub async fn audit_log(transfer_id: String, action: String, detail: String) -> Result<AuditEntry, String> {
    tokio::task::spawn_blocking(move || {
        // stdlib audit_log expects (action, details) — combine transfer_id into the action
        let full_action = format!("[{}] {}", transfer_id, action);
        let result = transfer::dispatch(
            "audit_log",
            vec![
                Value::String(full_action),
                Value::String(detail.clone()),
            ],
        )
        .ok_or("audit_log not available")?
        .map_err(|e| format!("Audit log failed: {}", e))?;

        let hash = get_struct_field(&result, "entry_hash")
            .map(|v| value_to_string(&v))
            .unwrap_or_default();
        let timestamp = get_struct_field(&result, "timestamp")
            .map(|v| value_to_string(&v))
            .unwrap_or_default();

        Ok(AuditEntry {
            timestamp,
            action,
            detail,
            hash,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn audit_verify(transfer_id: String) -> Result<AuditChainResult, String> {
    tokio::task::spawn_blocking(move || {
        let result = transfer::dispatch(
            "audit_verify",
            vec![Value::String(transfer_id)],
        )
        .ok_or("audit_verify not available")?
        .map_err(|e| format!("Audit verify failed: {}", e))?;

        let valid = get_struct_field(&result, "valid")
            .map(|v| matches!(v, Value::Bool(true)))
            .unwrap_or(false);
        let entries = get_struct_field(&result, "entries")
            .map(|v| value_to_u64(&v) as u32)
            .unwrap_or(0);

        Ok(AuditChainResult { valid, entries })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn audit_export(transfer_id: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let result = transfer::dispatch(
            "audit_export",
            vec![Value::String(transfer_id)],
        )
        .ok_or("audit_export not available")?
        .map_err(|e| format!("Audit export failed: {}", e))?;

        Ok(value_to_string(&result))
    })
    .await
    .map_err(|e| e.to_string())?
}

// ── Scheduling ────────────────────────────────────────────────

#[tauri::command]
#[specta::specta]
pub async fn schedule_create(config: ScheduleConfig) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let result = transfer::dispatch(
            "schedule_create",
            vec![
                Value::String(config.id.clone()),
                Value::String(config.cron),
                Value::String(config.source),
                Value::String(config.dest),
            ],
        )
        .ok_or("schedule_create not available")?
        .map_err(|e| format!("Schedule create failed: {}", e))?;

        Ok(value_to_string(&result))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn schedule_check(schedule_id: String) -> Result<bool, String> {
    tokio::task::spawn_blocking(move || {
        let result = transfer::dispatch(
            "schedule_check",
            vec![Value::String(schedule_id)],
        )
        .ok_or("schedule_check not available")?
        .map_err(|e| format!("Schedule check failed: {}", e))?;

        Ok(matches!(result, Value::Bool(true)))
    })
    .await
    .map_err(|e| e.to_string())?
}

// ── Key Rotation ──────────────────────────────────────────────

#[tauri::command]
#[specta::specta]
pub async fn key_rotation_check(key_id: String) -> Result<KeyRotationStatus, String> {
    tokio::task::spawn_blocking(move || {
        // stdlib key_rotation_check expects a Struct with "next_rotation" field.
        // Build a minimal schedule struct from the key_id.
        let schedule = Value::Struct {
            name: "KeyRotation".to_string(),
            fields: vec![
                ("key_id".to_string(), Value::String(key_id.clone())),
                ("next_rotation".to_string(), Value::String(String::new())),
            ],
        };
        let result = transfer::dispatch(
            "key_rotation_check",
            vec![schedule],
        )
        .ok_or("key_rotation_check not available")?
        .map_err(|e| format!("Key rotation check failed: {}", e))?;

        let due = get_struct_field(&result, "needs_rotation")
            .map(|v| matches!(v, Value::Bool(true)))
            .unwrap_or(false);
        let next_rotation = get_struct_field(&result, "next_rotation")
            .map(|v| value_to_string(&v))
            .unwrap_or_default();
        let current_time = get_struct_field(&result, "current_time")
            .map(|v| value_to_string(&v))
            .unwrap_or_default();

        Ok(KeyRotationStatus {
            key_id,
            version: 1,
            last_rotated: current_time,
            next_rotation,
            due,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn key_rotate(key_id: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let result = transfer::dispatch(
            "key_rotate",
            vec![Value::String(key_id), Value::String(String::new())],
        )
        .ok_or("key_rotate not available")?
        .map_err(|e| format!("Key rotation failed: {}", e))?;

        Ok(value_to_string(&result))
    })
    .await
    .map_err(|e| e.to_string())?
}

// ── Erasure Coding ────────────────────────────────────────────

#[derive(Serialize, Clone, Type)]
pub struct ErasureResult {
    pub shards: u32,
    pub data_shards: u32,
    pub shard_size: u64,
}

#[tauri::command]
#[specta::specta]
pub async fn erasure_encode(path: String, overhead: f64) -> Result<ErasureResult, String> {
    tokio::task::spawn_blocking(move || {
        let data = std::fs::read(&path)
            .map_err(|e| format!("Failed to read file: {}", e))?;

        // Encode binary data as base64 to avoid corruption from lossy UTF-8 conversion
        use base64::Engine;
        let data_str = base64::engine::general_purpose::STANDARD.encode(&data);
        let result = transfer::dispatch(
            "erasure_encode",
            vec![Value::String(data_str), Value::Float(overhead)],
        )
        .ok_or("erasure_encode not available")?
        .map_err(|e| format!("Erasure encode failed: {}", e))?;

        let k = get_struct_field(&result, "k")
            .map(|v| value_to_u64(&v) as u32)
            .unwrap_or(10);
        let n = get_struct_field(&result, "n")
            .map(|v| value_to_u64(&v) as u32)
            .unwrap_or(15);
        let shard_size = get_struct_field(&result, "shard_size")
            .map(|v| value_to_u64(&v))
            .unwrap_or(0);

        Ok(ErasureResult {
            shards: n,
            data_shards: k,
            shard_size,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

// ── Compression ───────────────────────────────────────────────

#[derive(Serialize, Clone, Type)]
pub struct CompressResult {
    pub original_size: u64,
    pub compressed_size: u64,
    pub ratio: f64,
    pub algorithm: String,
}

#[tauri::command]
#[specta::specta]
pub async fn compress_file(path: String, algorithm: String) -> Result<CompressResult, String> {
    tokio::task::spawn_blocking(move || {
        let data = std::fs::read(&path)
            .map_err(|e| format!("Failed to read file: {}", e))?;
        let original_size = data.len() as u64;

        // Encode binary data as base64 to avoid corruption from lossy UTF-8 conversion
        use base64::Engine;
        let data_str = base64::engine::general_purpose::STANDARD.encode(&data);
        let result = transfer::dispatch(
            "compress",
            vec![
                Value::String(data_str),
                Value::String(algorithm.clone()),
                Value::Int(3), // level
            ],
        )
        .ok_or("compress not available")?
        .map_err(|e| format!("Compression failed: {}", e))?;

        let compressed = value_to_string(&result);
        let compressed_size = compressed.len() as u64 / 2; // hex-encoded

        let out_path = format!("{}.zst", path);
        std::fs::write(&out_path, compressed.as_bytes())
            .map_err(|e| format!("Failed to write: {}", e))?;

        let ratio = if original_size > 0 {
            1.0 - (compressed_size as f64 / original_size as f64)
        } else {
            0.0
        };

        Ok(CompressResult {
            original_size,
            compressed_size,
            ratio,
            algorithm,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

// ── Block Sync ────────────────────────────────────────────────

#[derive(Serialize, Clone, Type)]
pub struct BlockSyncResult {
    pub blocks_changed: u32,
    pub blocks_total: u32,
    pub bytes_transferred: u64,
    pub elapsed_ms: u64,
}

#[tauri::command]
#[specta::specta]
pub async fn block_sync(src: String, dest: String) -> Result<BlockSyncResult, String> {
    tokio::task::spawn_blocking(move || {
        let start = std::time::Instant::now();

        let result = transfer::dispatch(
            "block_sync_file",
            vec![Value::String(src), Value::String(dest)],
        )
        .ok_or("block_sync_file not available")?
        .map_err(|e| format!("Block sync failed: {}", e))?;

        let blocks_changed = get_struct_field(&result, "blocks_transferred")
            .map(|v| value_to_u64(&v) as u32)
            .unwrap_or(0);
        let blocks_reused = get_struct_field(&result, "blocks_reused")
            .map(|v| value_to_u64(&v) as u32)
            .unwrap_or(0);
        let bytes_transferred = get_struct_field(&result, "bytes_transferred")
            .map(|v| value_to_u64(&v))
            .unwrap_or(0);

        Ok(BlockSyncResult {
            blocks_changed,
            blocks_total: blocks_changed + blocks_reused,
            bytes_transferred,
            elapsed_ms: start.elapsed().as_millis() as u64,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

// ── Two-Way Sync ──────────────────────────────────────────────

#[derive(Serialize, Clone, Type)]
pub struct TwoWaySyncResult {
    pub files_to_a: u32,
    pub files_to_b: u32,
    pub conflicts: u32,
    pub elapsed_ms: u64,
}

#[tauri::command]
#[specta::specta]
pub async fn twoway_sync(path_a: String, path_b: String) -> Result<TwoWaySyncResult, String> {
    tokio::task::spawn_blocking(move || {
        let start = std::time::Instant::now();

        let result = transfer::dispatch(
            "twoway_sync",
            vec![Value::String(path_a), Value::String(path_b)],
        )
        .ok_or("twoway_sync not available")?
        .map_err(|e| format!("Two-way sync failed: {}", e))?;

        let files_copied = get_struct_field(&result, "files_copied")
            .map(|v| value_to_u64(&v) as u32)
            .unwrap_or(0);
        let conflicts_resolved = get_struct_field(&result, "conflicts_resolved")
            .map(|v| value_to_u64(&v) as u32)
            .unwrap_or(0);
        let conflicts_skipped = get_struct_field(&result, "conflicts_skipped")
            .map(|v| value_to_u64(&v) as u32)
            .unwrap_or(0);

        Ok(TwoWaySyncResult {
            files_to_a: files_copied / 2, // approximate split
            files_to_b: files_copied - (files_copied / 2),
            conflicts: conflicts_resolved + conflicts_skipped,
            elapsed_ms: start.elapsed().as_millis() as u64,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

// ── Checkpoint / Resume ───────────────────────────────────────

#[derive(Serialize, Clone, Type)]
pub struct CheckpointInfo {
    pub transfer_id: String,
    pub bytes_done: u64,
    pub files_done: u32,
    pub timestamp: String,
}

#[tauri::command]
#[specta::specta]
pub async fn checkpoint_save(transfer_id: String, bytes_done: u64, files_done: u32) -> Result<bool, String> {
    tokio::task::spawn_blocking(move || {
        // stdlib checkpoint_save expects (transfer_id, state_value)
        // Pack bytes_done and files_done into a struct
        let state = Value::Struct {
            name: "CheckpointState".to_string(),
            fields: vec![
                ("bytes_done".to_string(), Value::Int(bytes_done as i128)),
                ("files_done".to_string(), Value::Int(files_done as i128)),
                ("timestamp".to_string(), Value::Int(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis() as i128
                )),
            ],
        };
        transfer::dispatch(
            "checkpoint_save",
            vec![
                Value::String(transfer_id),
                state,
            ],
        )
        .ok_or("checkpoint_save not available")?
        .map_err(|e| format!("Checkpoint save failed: {}", e))?;

        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn checkpoint_load(transfer_id: String) -> Result<CheckpointInfo, String> {
    tokio::task::spawn_blocking(move || {
        let result = transfer::dispatch(
            "checkpoint_load",
            vec![Value::String(transfer_id.clone())],
        )
        .ok_or("checkpoint_load not available")?
        .map_err(|e| format!("Checkpoint load failed: {}", e))?;

        // stdlib returns { found, data (JSON string), path, transfer_id }
        let found = get_struct_field(&result, "found")
            .map(|v| matches!(v, Value::Bool(true)))
            .unwrap_or(false);

        let (bytes_done, files_done, timestamp) = if found {
            // Parse the stored JSON data to extract our checkpoint state
            let data_json = get_struct_field(&result, "data")
                .map(|v| value_to_string(&v))
                .unwrap_or_default();
            // Try to parse as JSON object with bytes_done, files_done, timestamp
            let parsed: serde_json::Value = serde_json::from_str(&data_json).unwrap_or_default();
            let bd = parsed.get("bytes_done").and_then(|v| v.as_u64()).unwrap_or(0);
            let fd = parsed.get("files_done").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let ts = parsed.get("timestamp").and_then(|v| v.as_u64())
                .map(|ms| format!("{}ms", ms))
                .unwrap_or_default();
            (bd, fd, ts)
        } else {
            (0, 0, String::new())
        };

        Ok(CheckpointInfo {
            transfer_id,
            bytes_done,
            files_done,
            timestamp,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn checkpoint_delete(transfer_id: String) -> Result<bool, String> {
    tokio::task::spawn_blocking(move || {
        transfer::dispatch(
            "checkpoint_delete",
            vec![Value::String(transfer_id)],
        )
        .ok_or("checkpoint_delete not available")?
        .map_err(|e| format!("Checkpoint delete failed: {}", e))?;

        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())?
}
