use serde::{Deserialize, Serialize};
use specta::Type;
use std::time::Instant;
use tauri::ipc::Channel;

use super::{get_struct_field, value_to_u64};
use crate::progress::SyncProgress;
use tallow::interp::Value;
use tallow::stdlib::transfer;

#[derive(Deserialize, Clone, Type)]
#[allow(dead_code)]
pub struct SyncOptions {
    pub verify: bool,
    pub delete_extra: bool,
    pub jobs: u32,
}

#[derive(Serialize, Clone, Type)]
pub struct SyncResult {
    pub files_synced: u32,
    pub files_skipped: u32,
    pub bytes_transferred: u64,
    pub elapsed_ms: u64,
}

#[tauri::command]
#[specta::specta]
pub async fn delta_sync(
    src: String,
    dest: String,
    options: SyncOptions,
    on_progress: Channel<SyncProgress>,
) -> Result<SyncResult, String> {
    tokio::task::spawn_blocking(move || {
        let start = Instant::now();

        // Step 1: Scan source
        let _ = on_progress.send(SyncProgress::Scanning { path: src.clone() });
        let src_scan = transfer::dispatch(
            "delta_scan",
            vec![Value::String(src.clone())],
        )
        .ok_or("delta_scan not available")?
        .map_err(|e| format!("Source scan failed: {}", e))?;

        // Step 2: Scan destination
        let _ = on_progress.send(SyncProgress::Scanning {
            path: dest.clone(),
        });
        let dest_scan = transfer::dispatch(
            "delta_scan",
            vec![Value::String(dest.clone())],
        )
        .ok_or("delta_scan not available")?
        .map_err(|e| format!("Dest scan failed: {}", e))?;

        // Step 3: Compute diff
        let _ = on_progress.send(SyncProgress::Comparing { files_checked: 0 });
        let diff = transfer::dispatch(
            "delta_diff",
            vec![src_scan, dest_scan],
        )
        .ok_or("delta_diff not available")?
        .map_err(|e| format!("Diff failed: {}", e))?;

        // Step 4: Apply changes
        let apply_args = vec![
            diff,
            Value::String(src.clone()),
            Value::String(dest.clone()),
            Value::Bool(options.verify),
            Value::Int(options.jobs as i128),
        ];

        let result = transfer::dispatch("delta_apply", apply_args)
            .ok_or("delta_apply not available")?
            .map_err(|e| format!("Apply failed: {}", e))?;

        let elapsed_ms = start.elapsed().as_millis() as u64;

        // Extract result fields from tallow Value::Struct
        let files_synced = get_struct_field(&result, "files_synced")
            .map(|v| value_to_u64(&v) as u32)
            .unwrap_or(0);
        let files_skipped = get_struct_field(&result, "files_skipped")
            .map(|v| value_to_u64(&v) as u32)
            .unwrap_or(0);
        let bytes_transferred = get_struct_field(&result, "bytes_transferred")
            .map(|v| value_to_u64(&v))
            .unwrap_or(0);

        let _ = on_progress.send(SyncProgress::Complete {
            files_synced,
            files_skipped,
            elapsed_ms,
        });

        Ok(SyncResult {
            files_synced,
            files_skipped,
            bytes_transferred,
            elapsed_ms,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}
