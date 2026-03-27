//! Direct LAN transfer — no internet, no relay, no code phrase needed.
//! Sender picks a discovered peer by IP, sends directly over QUIC.

use serde::Serialize;
use specta::Type;

use super::{get_struct_field, value_to_string, value_to_u64};
use tallow::interp::Value;
use tallow::stdlib::transfer_net;

#[derive(Serialize, Clone, Type)]
pub struct LanSendResult {
    pub bytes_sent: u64,
    pub hash: String,
    pub rtt_ms: f64,
    pub elapsed_ms: u64,
    pub filename: String,
}

#[derive(Serialize, Clone, Type)]
pub struct LanReceiveResult {
    pub bytes_received: u64,
    pub hash: String,
    pub filename: String,
    pub output_path: String,
    pub elapsed_ms: u64,
}

/// Send a file directly to a LAN peer by IP address.
/// No internet, no relay, no code phrase — pure QUIC over LAN.
#[tauri::command]
#[specta::specta]
pub async fn lan_send_direct(
    file_path: String,
    peer_ip: String,
    port: u32,
) -> Result<LanSendResult, String> {
    tokio::task::spawn_blocking(move || {
        let start = std::time::Instant::now();
        let dest = format!("{}:{}", peer_ip, port);

        let result = transfer_net::dispatch(
            "quic_send_file",
            vec![Value::String(file_path.clone()), Value::String(dest)],
        )
        .ok_or("quic_send_file not available")?
        .map_err(|e| format!("LAN send failed: {}", e))?;

        let bytes_sent = get_struct_field(&result, "bytes_sent")
            .map(|v| value_to_u64(&v))
            .unwrap_or(0);
        let hash = get_struct_field(&result, "hash")
            .map(|v| value_to_string(&v))
            .unwrap_or_default();
        let rtt_ms = get_struct_field(&result, "rtt_ms")
            .map(|v| match v { Value::Float(f) => f, Value::Int(i) => i as f64, _ => 0.0 })
            .unwrap_or(0.0);
        let filename = std::path::Path::new(&file_path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();

        Ok(LanSendResult {
            bytes_sent,
            hash,
            rtt_ms,
            elapsed_ms: start.elapsed().as_millis() as u64,
            filename,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Listen for incoming LAN file transfer on a port.
/// Blocks until a file is received or timeout.
#[tauri::command]
#[specta::specta]
pub async fn lan_receive_direct(
    output_dir: String,
    port: u32,
    timeout_secs: u32,
) -> Result<LanReceiveResult, String> {
    tokio::task::spawn_blocking(move || {
        let start = std::time::Instant::now();
        let listen_addr = format!("0.0.0.0:{}", port);

        let result = transfer_net::dispatch(
            "quic_receive_file",
            vec![
                Value::String(listen_addr),
                Value::String(output_dir),
                Value::Int(timeout_secs as i128),
            ],
        )
        .ok_or("quic_receive_file not available")?
        .map_err(|e| format!("LAN receive failed: {}", e))?;

        let bytes_received = get_struct_field(&result, "bytes_received")
            .or_else(|| get_struct_field(&result, "size"))
            .map(|v| value_to_u64(&v))
            .unwrap_or(0);
        let hash = get_struct_field(&result, "hash")
            .map(|v| value_to_string(&v))
            .unwrap_or_default();
        let filename = get_struct_field(&result, "filename")
            .map(|v| value_to_string(&v))
            .unwrap_or_default();
        let output_path = get_struct_field(&result, "output_path")
            .or_else(|| get_struct_field(&result, "output_dir"))
            .or_else(|| get_struct_field(&result, "file"))
            .map(|v| value_to_string(&v))
            .unwrap_or_default();

        Ok(LanReceiveResult {
            bytes_received,
            hash,
            filename,
            output_path,
            elapsed_ms: start.elapsed().as_millis() as u64,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Send a directory to a LAN peer (packed + sent as single QUIC stream).
#[tauri::command]
#[specta::specta]
pub async fn lan_send_directory(
    dir_path: String,
    peer_ip: String,
    port: u32,
) -> Result<LanSendResult, String> {
    tokio::task::spawn_blocking(move || {
        let start = std::time::Instant::now();
        let dest = format!("{}:{}", peer_ip, port);

        let result = transfer_net::dispatch(
            "quic_send_dir_structured",
            vec![Value::String(dir_path.clone()), Value::String(dest)],
        )
        .ok_or("quic_send_dir_structured not available")?
        .map_err(|e| format!("LAN dir send failed: {}", e))?;

        let bytes_sent = get_struct_field(&result, "bytes_sent")
            .or_else(|| get_struct_field(&result, "total_bytes"))
            .map(|v| value_to_u64(&v))
            .unwrap_or(0);
        let hash = get_struct_field(&result, "hash")
            .map(|v| value_to_string(&v))
            .unwrap_or_default();

        let dirname = std::path::Path::new(&dir_path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();

        Ok(LanSendResult {
            bytes_sent,
            hash,
            rtt_ms: 0.0,
            elapsed_ms: start.elapsed().as_millis() as u64,
            filename: dirname,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}
