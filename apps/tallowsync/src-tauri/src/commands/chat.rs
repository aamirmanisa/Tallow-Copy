//! Chat IPC commands for the TallowSync desktop app.
//!
//! Provides Tauri commands for sending chat messages and retrieving history.
//! Uses tallow-protocol wire format and chat encryption.

use serde::{Deserialize, Serialize};
use specta::Type;

/// A chat message exchanged during an active relay session.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct ChatMessage {
    /// Unique message identifier (hex-encoded 16-byte random ID)
    pub id: String,
    /// Plaintext message content
    pub text: String,
    /// Display name of the sender
    pub sender: String,
    /// Unix timestamp in milliseconds
    pub timestamp: u64,
    /// Whether this message was sent by the local user
    pub is_mine: bool,
}

/// Send a chat message through the active relay session.
///
/// Currently returns the message for UI rendering. When the relay
/// connection is live, this will encrypt via `tallow_protocol::chat::encrypt`
/// and transmit as a `Message::ChatText` wire frame.
#[tauri::command]
#[specta::specta]
pub async fn chat_send(text: String) -> Result<ChatMessage, String> {
    // Generate a random 16-byte message ID (same format as wire protocol)
    let mut id_bytes = [0u8; 16];
    use rand::RngCore;
    rand::rng().fill_bytes(&mut id_bytes);
    let id = id_bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();

    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;

    let msg = ChatMessage {
        id,
        text,
        sender: "me".to_string(),
        timestamp,
        is_mine: true,
    };

    // TODO: When relay session is active:
    // 1. Encrypt with tallow_protocol::chat::encrypt::encrypt_chat_text()
    // 2. Wrap in Message::ChatText { message_id: id_bytes, sequence, ciphertext, nonce }
    // 3. Encode with commands::wire::encode_message()
    // 4. Send through relay WebSocket

    Ok(msg)
}

/// Get chat history for the current session.
///
/// Returns an empty list until session persistence is implemented.
#[tauri::command]
#[specta::specta]
pub async fn chat_history() -> Result<Vec<ChatMessage>, String> {
    // TODO: Return messages from current session store
    Ok(vec![])
}
