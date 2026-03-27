use serde::Serialize;
use specta::Type;

use super::{get_struct_field, value_to_string, value_to_u64};
use tallow::interp::Value;
use tallow::stdlib::transfer;

#[derive(Serialize, Clone, Type)]
pub struct CloudObject {
    pub key: String,
    pub size: u64,
    pub last_modified: String,
}

#[derive(Serialize, Clone, Type)]
pub struct CloudResult {
    pub success: bool,
    pub message: String,
    pub bytes_transferred: u64,
    pub elapsed_ms: u64,
}

#[derive(Serialize, Clone, Type)]
pub struct CloudProviderInfo {
    pub id: String,
    pub name: String,
    pub provider_type: String, // "s3" | "oauth" | "webdav"
    pub icon: String,
    pub free_tier: String,
    pub max_file_size: String,
    pub has_api: bool,
    pub speed_note: String,
}

/// Get all supported cloud providers with their metadata.
#[tauri::command]
#[specta::specta]
pub async fn cloud_providers() -> Vec<CloudProviderInfo> {
    vec![
        // ── S3-Compatible ─────────────────────────────────────
        CloudProviderInfo {
            id: "aws-s3".into(), name: "AWS S3".into(), provider_type: "s3".into(),
            icon: "s3".into(), free_tier: "5 GB (12 months)".into(),
            max_file_size: "5 TB".into(), has_api: true,
            speed_note: "Parallel multipart, 10K+ req/s".into(),
        },
        CloudProviderInfo {
            id: "backblaze-b2".into(), name: "Backblaze B2".into(), provider_type: "s3".into(),
            icon: "b2".into(), free_tier: "10 GB".into(),
            max_file_size: "10 TB".into(), has_api: true,
            speed_note: "$6/TB, 1 GB/day free egress".into(),
        },
        CloudProviderInfo {
            id: "wasabi".into(), name: "Wasabi".into(), provider_type: "s3".into(),
            icon: "wasabi".into(), free_tier: "None ($6.99/TB/mo)".into(),
            max_file_size: "5 TB".into(), has_api: true,
            speed_note: "Zero egress fees, no throttling".into(),
        },
        CloudProviderInfo {
            id: "cloudflare-r2".into(), name: "Cloudflare R2".into(), provider_type: "s3".into(),
            icon: "r2".into(), free_tier: "10 GB".into(),
            max_file_size: "5 TB".into(), has_api: true,
            speed_note: "Zero egress, 330+ edge PoPs".into(),
        },
        CloudProviderInfo {
            id: "idrive-e2".into(), name: "IDrive e2".into(), provider_type: "s3".into(),
            icon: "idrive".into(), free_tier: "10 GB".into(),
            max_file_size: "5 TB".into(), has_api: true,
            speed_note: "3x storage free egress/month".into(),
        },

        // ── OAuth REST Providers ──────────────────────────────
        CloudProviderInfo {
            id: "google-drive".into(), name: "Google Drive".into(), provider_type: "oauth".into(),
            icon: "gdrive".into(), free_tier: "15 GB".into(),
            max_file_size: "5 TB".into(), has_api: true,
            speed_note: "Resumable upload, 750 GB/day cap".into(),
        },
        CloudProviderInfo {
            id: "onedrive".into(), name: "Microsoft OneDrive".into(), provider_type: "oauth".into(),
            icon: "onedrive".into(), free_tier: "5 GB".into(),
            max_file_size: "250 GB".into(), has_api: true,
            speed_note: "Azure backbone, 320 KiB chunk align".into(),
        },
        CloudProviderInfo {
            id: "dropbox".into(), name: "Dropbox".into(), provider_type: "oauth".into(),
            icon: "dropbox".into(), free_tier: "2 GB".into(),
            max_file_size: "2 TB".into(), has_api: true,
            speed_note: "Session-based chunked upload".into(),
        },
        CloudProviderInfo {
            id: "pcloud".into(), name: "pCloud".into(), provider_type: "oauth".into(),
            icon: "pcloud".into(), free_tier: "10 GB".into(),
            max_file_size: "Unlimited".into(), has_api: true,
            speed_note: "No speed limits, EU/US regions".into(),
        },
        CloudProviderInfo {
            id: "box".into(), name: "Box".into(), provider_type: "oauth".into(),
            icon: "box".into(), free_tier: "10 GB".into(),
            max_file_size: "500 GB".into(), has_api: true,
            speed_note: "Parallel chunked upload, CDN".into(),
        },
        CloudProviderInfo {
            id: "mega".into(), name: "MEGA".into(), provider_type: "oauth".into(),
            icon: "mega".into(), free_tier: "20 GB".into(),
            max_file_size: "Unlimited".into(), has_api: true,
            speed_note: "E2E encrypted, RAID-like 6-stream".into(),
        },

        // ── WebDAV Providers ──────────────────────────────────
        CloudProviderInfo {
            id: "nextcloud".into(), name: "Nextcloud".into(), provider_type: "webdav".into(),
            icon: "nextcloud".into(), free_tier: "Self-hosted".into(),
            max_file_size: "Configurable".into(), has_api: true,
            speed_note: "Chunked v2, bulk upload API".into(),
        },
        CloudProviderInfo {
            id: "hetzner".into(), name: "Hetzner Storage Box".into(), provider_type: "webdav".into(),
            icon: "hetzner".into(), free_tier: "None (€3.29/TB/mo)".into(),
            max_file_size: "Unlimited".into(), has_api: true,
            speed_note: "WebDAV/SFTP, unlimited traffic".into(),
        },
    ]
}

// ── S3-Compatible Operations ─────────────────────────────────────────────────
// These work for AWS S3, Backblaze B2, Wasabi, Cloudflare R2, IDrive e2
// The provider is distinguished by the endpoint URL.

#[tauri::command]
#[specta::specta]
pub async fn cloud_s3_list(bucket: String, prefix: String) -> Result<Vec<CloudObject>, String> {
    tokio::task::spawn_blocking(move || {
        let result = transfer::dispatch(
            "cloud_s3_list",
            vec![Value::String(bucket), Value::String(prefix)],
        )
        .ok_or("cloud_s3_list not available")?
        .map_err(|e| format!("S3 list failed: {}", e))?;
        parse_cloud_objects(result)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn cloud_s3_upload(
    bucket: String,
    key: String,
    file_path: String,
) -> Result<CloudResult, String> {
    tokio::task::spawn_blocking(move || {
        let start = std::time::Instant::now();
        let size = std::fs::metadata(&file_path).map(|m| m.len()).unwrap_or(0);

        transfer::dispatch(
            "cloud_s3_upload",
            vec![
                Value::String(bucket),
                Value::String(key),
                Value::String(file_path),
            ],
        )
        .ok_or("cloud_s3_upload not available")?
        .map_err(|e| format!("S3 upload failed: {}", e))?;

        Ok(CloudResult {
            success: true,
            message: "Upload complete".to_string(),
            bytes_transferred: size,
            elapsed_ms: start.elapsed().as_millis() as u64,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn cloud_s3_download(
    bucket: String,
    key: String,
    dest: String,
) -> Result<CloudResult, String> {
    tokio::task::spawn_blocking(move || {
        let start = std::time::Instant::now();

        transfer::dispatch(
            "cloud_s3_download",
            vec![
                Value::String(bucket),
                Value::String(key),
                Value::String(dest.clone()),
            ],
        )
        .ok_or("cloud_s3_download not available")?
        .map_err(|e| format!("S3 download failed: {}", e))?;

        let size = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);

        Ok(CloudResult {
            success: true,
            message: "Download complete".to_string(),
            bytes_transferred: size,
            elapsed_ms: start.elapsed().as_millis() as u64,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn cloud_s3_delete(bucket: String, key: String) -> Result<CloudResult, String> {
    tokio::task::spawn_blocking(move || {
        transfer::dispatch(
            "cloud_s3_delete",
            vec![Value::String(bucket), Value::String(key)],
        )
        .ok_or("cloud_s3_delete not available")?
        .map_err(|e| format!("S3 delete failed: {}", e))?;

        Ok(CloudResult {
            success: true,
            message: "Deleted".to_string(),
            bytes_transferred: 0,
            elapsed_ms: 0,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

// ── Google Cloud Storage ─────────────────────────────────────────────────────

#[tauri::command]
#[specta::specta]
pub async fn cloud_gcs_list(bucket: String, prefix: String) -> Result<Vec<CloudObject>, String> {
    tokio::task::spawn_blocking(move || {
        let result = transfer::dispatch(
            "cloud_gcs_list",
            vec![Value::String(bucket), Value::String(prefix)],
        )
        .ok_or("cloud_gcs_list not available")?
        .map_err(|e| format!("GCS list failed: {}", e))?;
        parse_cloud_objects(result)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn cloud_gcs_upload(
    bucket: String,
    key: String,
    file_path: String,
) -> Result<CloudResult, String> {
    tokio::task::spawn_blocking(move || {
        let start = std::time::Instant::now();
        let size = std::fs::metadata(&file_path).map(|m| m.len()).unwrap_or(0);

        transfer::dispatch(
            "cloud_gcs_upload",
            vec![
                Value::String(bucket),
                Value::String(key),
                Value::String(file_path),
            ],
        )
        .ok_or("cloud_gcs_upload not available")?
        .map_err(|e| format!("GCS upload failed: {}", e))?;

        Ok(CloudResult {
            success: true,
            message: "Upload complete".to_string(),
            bytes_transferred: size,
            elapsed_ms: start.elapsed().as_millis() as u64,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn cloud_gcs_download(
    bucket: String,
    key: String,
    dest: String,
) -> Result<CloudResult, String> {
    tokio::task::spawn_blocking(move || {
        let start = std::time::Instant::now();

        transfer::dispatch(
            "cloud_gcs_download",
            vec![
                Value::String(bucket),
                Value::String(key),
                Value::String(dest.clone()),
            ],
        )
        .ok_or("cloud_gcs_download not available")?
        .map_err(|e| format!("GCS download failed: {}", e))?;

        let size = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);

        Ok(CloudResult {
            success: true,
            message: "Download complete".to_string(),
            bytes_transferred: size,
            elapsed_ms: start.elapsed().as_millis() as u64,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

// ── Azure Blob ───────────────────────────────────────────────────────────────

#[tauri::command]
#[specta::specta]
pub async fn cloud_azure_list(
    container: String,
    prefix: String,
) -> Result<Vec<CloudObject>, String> {
    tokio::task::spawn_blocking(move || {
        let result = transfer::dispatch(
            "cloud_azure_list",
            vec![Value::String(container), Value::String(prefix)],
        )
        .ok_or("cloud_azure_list not available")?
        .map_err(|e| format!("Azure list failed: {}", e))?;
        parse_cloud_objects(result)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn cloud_azure_upload(
    container: String,
    key: String,
    file_path: String,
) -> Result<CloudResult, String> {
    tokio::task::spawn_blocking(move || {
        let start = std::time::Instant::now();
        let size = std::fs::metadata(&file_path).map(|m| m.len()).unwrap_or(0);

        transfer::dispatch(
            "cloud_azure_upload",
            vec![
                Value::String(container),
                Value::String(key),
                Value::String(file_path),
            ],
        )
        .ok_or("cloud_azure_upload not available")?
        .map_err(|e| format!("Azure upload failed: {}", e))?;

        Ok(CloudResult {
            success: true,
            message: "Upload complete".to_string(),
            bytes_transferred: size,
            elapsed_ms: start.elapsed().as_millis() as u64,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn cloud_azure_download(
    container: String,
    key: String,
    dest: String,
) -> Result<CloudResult, String> {
    tokio::task::spawn_blocking(move || {
        let start = std::time::Instant::now();

        transfer::dispatch(
            "cloud_azure_download",
            vec![
                Value::String(container),
                Value::String(key),
                Value::String(dest.clone()),
            ],
        )
        .ok_or("cloud_azure_download not available")?
        .map_err(|e| format!("Azure download failed: {}", e))?;

        let size = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);

        Ok(CloudResult {
            success: true,
            message: "Download complete".to_string(),
            bytes_transferred: size,
            elapsed_ms: start.elapsed().as_millis() as u64,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

// ── Helpers ──────────────────────────────────────────────────────────────────

fn parse_cloud_objects(result: Value) -> Result<Vec<CloudObject>, String> {
    let mut objects = Vec::new();
    if let Value::Array(items) = result {
        for item in items {
            let key = get_struct_field(&item, "key")
                .map(|v| value_to_string(&v))
                .unwrap_or_default();
            let size = get_struct_field(&item, "size")
                .map(|v| value_to_u64(&v))
                .unwrap_or(0);
            let last_modified = get_struct_field(&item, "last_modified")
                .map(|v| value_to_string(&v))
                .unwrap_or_default();
            objects.push(CloudObject {
                key,
                size,
                last_modified,
            });
        }
    }
    Ok(objects)
}
