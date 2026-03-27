use serde::Serialize;
use specta::Type;

use super::{get_struct_field, value_to_string};
use tallow::interp::Value;
use tallow::stdlib::transfer;

#[derive(Serialize, Clone, Type)]
pub struct EncryptResult {
    pub output_path: String,
    pub original_size: u64,
    pub encrypted_size: u64,
}

#[derive(Serialize, Clone, Type)]
pub struct DecryptResult {
    pub output_path: String,
    pub size: u64,
}

#[derive(Serialize, Clone, Type)]
pub struct HashResult {
    pub hash: String,
    pub algorithm: String,
    pub size: u64,
}

#[tauri::command]
#[specta::specta]
pub async fn encrypt_file(path: String, password: String) -> Result<EncryptResult, String> {
    tokio::task::spawn_blocking(move || {
        let original_size = std::fs::metadata(&path)
            .map(|m| m.len())
            .unwrap_or(0);

        let out_path = format!("{}.enc", path);
        let result = transfer::dispatch(
            "vault_encrypt_file",
            vec![Value::String(path.clone()), Value::String(out_path.clone()), Value::String(password)],
        )
        .ok_or("vault_encrypt_file not available")?
        .map_err(|e| format!("Encryption failed: {}", e))?;

        let output_path = get_struct_field(&result, "output_path")
            .map(|v| value_to_string(&v))
            .unwrap_or(out_path);

        let encrypted_size = std::fs::metadata(&output_path)
            .map(|m| m.len())
            .unwrap_or(0);

        Ok(EncryptResult {
            output_path,
            original_size,
            encrypted_size,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn decrypt_file(path: String, password: String) -> Result<DecryptResult, String> {
    tokio::task::spawn_blocking(move || {
        let out_path = path.trim_end_matches(".enc").to_string();
        let result = transfer::dispatch(
            "vault_decrypt_file",
            vec![Value::String(path.clone()), Value::String(out_path.clone()), Value::String(password)],
        )
        .ok_or("vault_decrypt_file not available")?
        .map_err(|e| format!("Decryption failed: {}", e))?;

        let output_path = get_struct_field(&result, "output_path")
            .map(|v| value_to_string(&v))
            .unwrap_or(out_path);

        let size = std::fs::metadata(&output_path)
            .map(|m| m.len())
            .unwrap_or(0);

        Ok(DecryptResult { output_path, size })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn hash_file(path: String) -> Result<HashResult, String> {
    tokio::task::spawn_blocking(move || {
        let size = std::fs::metadata(&path)
            .map(|m| m.len())
            .unwrap_or(0);

        let result = transfer::dispatch(
            "file_hash",
            vec![Value::String(path)],
        )
        .ok_or("file_hash not available")?
        .map_err(|e| format!("Hash failed: {}", e))?;

        let hash = value_to_string(&result);

        Ok(HashResult {
            hash,
            algorithm: "BLAKE3".to_string(),
            size,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn encrypt_directory(path: String, password: String) -> Result<EncryptResult, String> {
    tokio::task::spawn_blocking(move || {
        let original_size = dir_size(&path);

        let out_path = format!("{}.enc", path);
        let result = transfer::dispatch(
            "vault_encrypt_dir",
            vec![Value::String(path.clone()), Value::String(out_path.clone()), Value::String(password)],
        )
        .ok_or("vault_encrypt_dir not available")?
        .map_err(|e| format!("Directory encryption failed: {}", e))?;

        let output_path = get_struct_field(&result, "output_path")
            .map(|v| value_to_string(&v))
            .unwrap_or(out_path);

        let encrypted_size = if std::path::Path::new(&output_path).is_dir() {
            dir_size(&output_path)
        } else {
            std::fs::metadata(&output_path).map(|m| m.len()).unwrap_or(0)
        };

        Ok(EncryptResult {
            output_path,
            original_size,
            encrypted_size,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn decrypt_directory(path: String, password: String) -> Result<DecryptResult, String> {
    tokio::task::spawn_blocking(move || {
        let out_path = path.trim_end_matches(".enc").to_string();
        let result = transfer::dispatch(
            "vault_decrypt_dir",
            vec![Value::String(path.clone()), Value::String(out_path.clone()), Value::String(password)],
        )
        .ok_or("vault_decrypt_dir not available")?
        .map_err(|e| format!("Directory decryption failed: {}", e))?;

        let output_path = get_struct_field(&result, "output_path")
            .map(|v| value_to_string(&v))
            .unwrap_or(out_path);

        let size = if std::path::Path::new(&output_path).is_dir() {
            dir_size(&output_path)
        } else {
            std::fs::metadata(&output_path).map(|m| m.len()).unwrap_or(0)
        };

        Ok(DecryptResult { output_path, size })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Calculate total size of all files in a directory.
fn dir_size(path: &str) -> u64 {
    let mut total = 0u64;
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                total += dir_size(&p.to_string_lossy());
            } else if let Ok(m) = p.metadata() {
                total += m.len();
            }
        }
    }
    total
}
