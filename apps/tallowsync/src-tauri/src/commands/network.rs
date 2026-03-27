use serde::Serialize;
use specta::Type;

use super::{get_struct_field, value_to_string, value_to_u64};
use tallow::interp::Value;
use tallow::stdlib::transfer_net;

#[derive(Serialize, Clone, Type)]
pub struct CodePhrase {
    pub code: String,
    pub port: u32,
}

#[derive(Serialize, Clone, Type)]
pub struct NetworkPeer {
    pub name: String,
    pub ip: String,
    pub bandwidth_mbps: f64,
}

#[derive(Serialize, Clone, Type)]
pub struct SendResult {
    pub bytes_sent: u64,
    pub elapsed_ms: u64,
    pub verified: bool,
}

#[tauri::command]
#[specta::specta]
pub async fn generate_code() -> Result<CodePhrase, String> {
    tokio::task::spawn_blocking(|| {
        let result = transfer_net::dispatch("generate_code", vec![])
            .ok_or("generate_code not available")?
            .map_err(|e| format!("Code generation failed: {}", e))?;

        // Result is a struct with "code" and "port" fields, or a plain string
        let code = get_struct_field(&result, "code")
            .map(|v| value_to_string(&v))
            .unwrap_or_else(|| value_to_string(&result));

        let port = get_struct_field(&result, "port")
            .map(|v| value_to_u64(&v) as u32)
            .unwrap_or_else(|| {
                // Derive port from code via code_to_port
                transfer_net::dispatch(
                    "code_to_port",
                    vec![Value::String(code.clone())],
                )
                .and_then(|r| r.ok())
                .and_then(|v| get_struct_field(&v, "port"))
                .map(|v| value_to_u64(&v) as u32)
                .unwrap_or(0)
            });

        Ok(CodePhrase { code, port })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn lan_discover() -> Result<Vec<NetworkPeer>, String> {
    tokio::task::spawn_blocking(|| {
        let result = tallow::stdlib::transfer::dispatch("lan_discover", vec![])
            .ok_or("lan_discover not available")?
            .map_err(|e| format!("LAN discovery failed: {}", e))?;

        let mut peers = Vec::new();
        if let Value::Array(items) = result {
            for item in items {
                let name = get_struct_field(&item, "name")
                    .map(|v| value_to_string(&v))
                    .unwrap_or_default();
                let ip = get_struct_field(&item, "ip")
                    .map(|v| value_to_string(&v))
                    .unwrap_or_default();
                let bw = get_struct_field(&item, "estimated_bandwidth_mbps")
                    .map(|v| match v {
                        Value::Float(f) => f,
                        Value::Int(i) => i as f64,
                        _ => 0.0,
                    })
                    .unwrap_or(0.0);
                peers.push(NetworkPeer {
                    name,
                    ip,
                    bandwidth_mbps: bw,
                });
            }
        }
        Ok(peers)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn quic_send(path: String, code: String, _streams: u32) -> Result<SendResult, String> {
    tokio::task::spawn_blocking(move || {
        let start = std::time::Instant::now();

        // Resolve code phrase to port via code_to_port, then connect to 127.0.0.1:port.
        // If the code already looks like an address (contains ':'), use it directly.
        let dest_addr = if code.contains(':') {
            code.clone()
        } else {
            let port_result = transfer_net::dispatch(
                "code_to_port",
                vec![Value::String(code.clone())],
            )
            .ok_or("code_to_port not available")?
            .map_err(|e| format!("Code resolve failed: {}", e))?;

            let port = get_struct_field(&port_result, "port")
                .map(|v| value_to_u64(&v))
                .unwrap_or(6881);
            format!("127.0.0.1:{}", port)
        };

        let result = transfer_net::dispatch(
            "quic_send_file",
            vec![
                Value::String(path),
                Value::String(dest_addr),
            ],
        )
        .ok_or("quic_send_file not available")?
        .map_err(|e| format!("QUIC send failed: {}", e))?;

        let bytes_sent = get_struct_field(&result, "bytes_sent")
            .map(|v| value_to_u64(&v))
            .unwrap_or(0);

        Ok(SendResult {
            bytes_sent,
            elapsed_ms: start.elapsed().as_millis() as u64,
            verified: true,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn quic_receive(code: String, dest: String) -> Result<SendResult, String> {
    tokio::task::spawn_blocking(move || {
        let start = std::time::Instant::now();

        // Resolve code phrase to port, then listen on 0.0.0.0:port.
        // If the code already looks like an address, use it directly.
        let listen_addr = if code.contains(':') {
            code.clone()
        } else {
            let port_result = transfer_net::dispatch(
                "code_to_port",
                vec![Value::String(code.clone())],
            )
            .ok_or("code_to_port not available")?
            .map_err(|e| format!("Code resolve failed: {}", e))?;

            let port = get_struct_field(&port_result, "port")
                .map(|v| value_to_u64(&v))
                .unwrap_or(6881);
            format!("0.0.0.0:{}", port)
        };

        let result = transfer_net::dispatch(
            "quic_receive_file",
            vec![Value::String(listen_addr), Value::String(dest)],
        )
        .ok_or("quic_receive_file not available")?
        .map_err(|e| format!("QUIC receive failed: {}", e))?;

        let bytes_sent = get_struct_field(&result, "bytes_received")
            .map(|v| value_to_u64(&v))
            .unwrap_or(0);

        Ok(SendResult {
            bytes_sent,
            elapsed_ms: start.elapsed().as_millis() as u64,
            verified: true,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn relay_send(path: String, code: String) -> Result<SendResult, String> {
    tokio::task::spawn_blocking(move || {
        let start = std::time::Instant::now();

        let result = transfer_net::dispatch(
            "relay_send",
            vec![Value::String(path), Value::String("relay.tallow-lang.org:6880".to_string()), Value::String(code)],
        )
        .ok_or("relay_send not available")?
        .map_err(|e| format!("Relay send failed: {}", e))?;

        let bytes_sent = get_struct_field(&result, "size")
            .map(|v| value_to_u64(&v))
            .unwrap_or(0);

        Ok(SendResult {
            bytes_sent,
            elapsed_ms: start.elapsed().as_millis() as u64,
            verified: true,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn relay_receive(code: String, dest: String) -> Result<SendResult, String> {
    tokio::task::spawn_blocking(move || {
        let start = std::time::Instant::now();

        let result = transfer_net::dispatch(
            "relay_receive",
            vec![Value::String(code), Value::String(dest)],
        )
        .ok_or("relay_receive not available")?
        .map_err(|e| format!("Relay receive failed: {}", e))?;

        let bytes_sent = get_struct_field(&result, "size")
            .map(|v| value_to_u64(&v))
            .unwrap_or(0);

        Ok(SendResult {
            bytes_sent,
            elapsed_ms: start.elapsed().as_millis() as u64,
            verified: true,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}
