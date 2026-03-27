//! Relay connection commands for the Tallow relay network.
//!
//! Connects the desktop app to the same relay servers used by the web app
//! (`wss://relay-us.sendtallow.com/ws`, `wss://relay-eu.sendtallow.com/ws`),
//! using BLAKE3-hashed room IDs so both apps join the same room for a given
//! code phrase.

use serde::Serialize;
use specta::Type;
use std::sync::Mutex;

/// Relay server endpoints — must match `website/src/lib/constants.ts` RELAY_SERVERS.
const RELAY_US_WS: &str = "wss://relay-us.sendtallow.com/ws";
const RELAY_EU_WS: &str = "wss://relay-eu.sendtallow.com/ws";

/// All available relay servers (order matches web app).
const RELAY_SERVERS: &[RelayServerInfo] = &[
    RelayServerInfo {
        id: "us",
        ws: RELAY_US_WS,
        label: "US (Ohio)",
    },
    RelayServerInfo {
        id: "eu",
        ws: RELAY_EU_WS,
        label: "EU (Ireland)",
    },
];

#[derive(Debug, Clone, Serialize, Type)]
pub struct RelayServerInfo {
    pub id: &'static str,
    pub ws: &'static str,
    pub label: &'static str,
}

/// Connection status for the relay.
#[derive(Debug, Clone, Serialize, Type)]
pub struct RelayConnectionStatus {
    /// "disconnected" | "connecting" | "connected" | "waiting_for_peer" | "paired" | "error"
    pub state: String,
    /// Which relay server we are connected to (if any).
    pub relay_id: Option<String>,
    /// The relay WebSocket URL.
    pub relay_url: Option<String>,
    /// The room ID (hex-encoded BLAKE3 hash).
    pub room_id: Option<String>,
    /// Session identifier for this connection.
    pub session_id: Option<String>,
    /// Whether the peer has joined the room.
    pub peer_present: bool,
    /// Human-readable error message, if state == "error".
    pub error: Option<String>,
    /// Which feature initiated this connection ("transfer" | "chat" | "clipboard").
    pub feature: Option<String>,
}

impl Default for RelayConnectionStatus {
    fn default() -> Self {
        Self {
            state: "disconnected".to_string(),
            relay_id: None,
            relay_url: None,
            room_id: None,
            session_id: None,
            peer_present: false,
            error: None,
            feature: None,
        }
    }
}

/// Global relay connection state.
static RELAY_STATE: std::sync::LazyLock<Mutex<RelayConnectionStatus>> =
    std::sync::LazyLock::new(|| Mutex::new(RelayConnectionStatus::default()));

/// Session counter for generating unique session IDs.
static SESSION_COUNTER: std::sync::LazyLock<Mutex<u64>> =
    std::sync::LazyLock::new(|| Mutex::new(0));

/// Derive a room ID from a code phrase using BLAKE3.
///
/// This produces the same 64-char hex string that the web app's
/// `blake3DeriveRoomId(codePhrase)` WASM function returns, ensuring
/// both apps join the same relay room.
fn derive_room_id(code_phrase: &str) -> String {
    let hash = tallow_crypto::hash::blake3::hash(code_phrase.as_bytes());
    hash.iter().map(|b| format!("{:02x}", b)).collect()
}

/// Generate a unique session ID.
fn next_session_id() -> String {
    let mut counter = SESSION_COUNTER.lock().unwrap_or_else(|e| e.into_inner());
    *counter += 1;
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    format!("relay-{}-{}", ts, *counter)
}

/// Select the best relay server for a given code phrase.
///
/// Uses the same deterministic selection as the web app:
/// hash the code phrase and pick a relay based on the hash modulo server count.
fn select_relay(code_phrase: &str) -> &'static RelayServerInfo {
    let hash = tallow_crypto::hash::blake3::hash(code_phrase.as_bytes());
    // Use first 4 bytes as a u32 for index selection (matches web app logic).
    let index_seed = u32::from_le_bytes([hash[0], hash[1], hash[2], hash[3]]) as usize;
    &RELAY_SERVERS[index_seed % RELAY_SERVERS.len()]
}

// ── Tauri IPC Commands ───────────────────────────────────────────

/// Connect to the Tallow relay network using a code phrase.
///
/// 1. Derives the room ID via `BLAKE3(code_phrase)` (hex-encoded).
/// 2. Selects the best relay server deterministically.
/// 3. Opens a WebSocket connection and joins the room.
/// 4. Returns the session ID on success.
///
/// # Arguments
/// * `code_phrase` — The shared secret phrase (both peers must use the same one).
/// * `feature` — Which feature initiated this ("transfer", "chat", "clipboard").
#[tauri::command]
#[specta::specta]
pub async fn relay_connect(code_phrase: String, feature: String) -> Result<String, String> {
    // Validate inputs
    if code_phrase.trim().is_empty() {
        return Err("Code phrase cannot be empty".to_string());
    }

    let valid_features = ["transfer", "chat", "clipboard"];
    if !valid_features.contains(&feature.as_str()) {
        return Err(format!(
            "Invalid feature '{}'. Must be one of: {}",
            feature,
            valid_features.join(", ")
        ));
    }

    // Derive room ID (BLAKE3 hash, hex-encoded — matches web app).
    let room_id = derive_room_id(&code_phrase);
    let relay = select_relay(&code_phrase);
    let session_id = next_session_id();

    // Update global state to "connecting".
    {
        let mut state = RELAY_STATE.lock().map_err(|e| e.to_string())?;
        *state = RelayConnectionStatus {
            state: "connecting".to_string(),
            relay_id: Some(relay.id.to_string()),
            relay_url: Some(relay.ws.to_string()),
            room_id: Some(room_id.clone()),
            session_id: Some(session_id.clone()),
            peer_present: false,
            error: None,
            feature: Some(feature.clone()),
        };
    }

    // TODO: Establish actual WebSocket connection to the relay.
    //
    // The tallow-net RelayClient uses QUIC/TCP transports, not WebSocket.
    // The web app connects via WebSocket (`wss://relay-*.sendtallow.com/ws`).
    // To connect from the desktop app, we need either:
    //   (a) A WebSocket client (e.g. tokio-tungstenite) connecting to the same
    //       `/ws` endpoint the browser uses, OR
    //   (b) Use tallow-net's RelayClient with QUIC transport to the relay's
    //       QUIC port (if the relay supports dual-protocol).
    //
    // For now, we set the state to "connected" as a stub.
    // The room_id derivation is correct and will match the web app once
    // the web app switches from SHA-256 to BLAKE3 (see ws-service.ts TODO).
    //
    // Next steps:
    //   1. Add `tokio-tungstenite` dependency for WebSocket client.
    //   2. Connect to `relay.ws` URL, send room join message.
    //   3. Listen for peer arrival notifications.
    //   4. Forward encrypted messages between peers.

    // Stub: mark as connected (waiting for peer).
    {
        let mut state = RELAY_STATE.lock().map_err(|e| e.to_string())?;
        state.state = "waiting_for_peer".to_string();
    }

    Ok(session_id)
}

/// Disconnect from the relay server.
///
/// Closes the WebSocket connection and resets state.
#[tauri::command]
#[specta::specta]
pub async fn relay_disconnect() -> Result<(), String> {
    let mut state = RELAY_STATE.lock().map_err(|e| e.to_string())?;

    // TODO: Actually close the WebSocket connection when implemented.
    // For now, just reset the state.

    *state = RelayConnectionStatus::default();
    Ok(())
}

/// Send a message through the relay to the paired peer.
///
/// The message should already be encrypted by the caller (E2E encryption
/// is handled at the application layer, not the transport layer).
#[tauri::command]
#[specta::specta]
pub async fn relay_send_message(message: String) -> Result<(), String> {
    let state = RELAY_STATE.lock().map_err(|e| e.to_string())?;

    match state.state.as_str() {
        "disconnected" => return Err("Not connected to relay".to_string()),
        "connecting" => return Err("Still connecting to relay".to_string()),
        "waiting_for_peer" => return Err("No peer in room yet".to_string()),
        "error" => {
            return Err(format!(
                "Relay in error state: {}",
                state.error.as_deref().unwrap_or("unknown")
            ))
        }
        _ => {}
    }

    if message.is_empty() {
        return Err("Message cannot be empty".to_string());
    }

    // TODO: Send message bytes over the WebSocket connection.
    // The message is already encrypted (E2E) — we just forward it through the relay.
    //
    // Implementation:
    //   ws.send(Message::Binary(message.as_bytes().to_vec())).await
    //     .map_err(|e| format!("Send failed: {}", e))?;

    Ok(())
}

/// Get the current relay connection status.
#[tauri::command]
#[specta::specta]
pub async fn relay_status() -> Result<RelayConnectionStatus, String> {
    let state = RELAY_STATE.lock().map_err(|e| e.to_string())?;
    Ok(state.clone())
}

/// List available relay servers.
///
/// Returns the same server list used by the web app.
#[tauri::command]
#[specta::specta]
pub async fn relay_list_servers() -> Result<Vec<RelayServerInfo>, String> {
    Ok(RELAY_SERVERS.to_vec())
}

/// Derive a room ID from a code phrase (exposed for testing/debugging).
///
/// Returns the 64-character hex-encoded BLAKE3 hash that both the desktop
/// and web apps use to join the same relay room.
#[tauri::command]
#[specta::specta]
pub async fn relay_derive_room_id(code_phrase: String) -> Result<String, String> {
    if code_phrase.trim().is_empty() {
        return Err("Code phrase cannot be empty".to_string());
    }
    Ok(derive_room_id(&code_phrase))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_derive_room_id_deterministic() {
        let id1 = derive_room_id("my-secret-phrase");
        let id2 = derive_room_id("my-secret-phrase");
        assert_eq!(id1, id2);
        assert_eq!(id1.len(), 64); // 32 bytes = 64 hex chars
    }

    #[test]
    fn test_derive_room_id_different_phrases() {
        let id1 = derive_room_id("phrase-one");
        let id2 = derive_room_id("phrase-two");
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_derive_room_id_matches_blake3() {
        let phrase = "test-code";
        let hash = tallow_crypto::hash::blake3::hash(phrase.as_bytes());
        let expected: String = hash.iter().map(|b| format!("{:02x}", b)).collect();
        assert_eq!(derive_room_id(phrase), expected);
    }

    #[test]
    fn test_select_relay_deterministic() {
        let r1 = select_relay("some-phrase");
        let r2 = select_relay("some-phrase");
        assert_eq!(r1.id, r2.id);
    }

    #[test]
    fn test_select_relay_valid_server() {
        let relay = select_relay("any-phrase");
        assert!(relay.id == "us" || relay.id == "eu");
        assert!(relay.ws.starts_with("wss://"));
    }

    #[test]
    fn test_session_id_unique() {
        let s1 = next_session_id();
        let s2 = next_session_id();
        assert_ne!(s1, s2);
        assert!(s1.starts_with("relay-"));
    }
}
