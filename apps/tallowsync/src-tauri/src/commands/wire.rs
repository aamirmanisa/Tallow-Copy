//! Wire format helpers for encoding/decoding tallow-protocol messages.
//!
//! Wraps the tallow-protocol codec for use by Tauri IPC commands.

use bytes::BytesMut;
use tallow_protocol::wire::{Message, TallowCodec};

/// Encode a [`Message`] to bytes for relay transmission.
///
/// Returns the framed bytes (4-byte BE length prefix + postcard payload).
pub fn encode_message(msg: &Message) -> Result<Vec<u8>, String> {
    let mut codec = TallowCodec::new();
    let mut buf = BytesMut::new();
    codec
        .encode_msg(msg, &mut buf)
        .map_err(|e| e.to_string())?;
    Ok(buf.to_vec())
}

/// Decode bytes from relay into a [`Message`].
///
/// Expects a complete framed message (length prefix + payload).
/// Returns `Err` if the data is incomplete or malformed.
pub fn decode_message(data: &[u8]) -> Result<Message, String> {
    let mut codec = TallowCodec::new();
    let mut buf = BytesMut::from(data);
    codec
        .decode_msg(&mut buf)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "incomplete message: need more data".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_ping() {
        let msg = Message::Ping;
        let bytes = encode_message(&msg).unwrap();
        let decoded = decode_message(&bytes).unwrap();
        assert_eq!(decoded, msg);
    }

    #[test]
    fn test_roundtrip_chat_text() {
        let msg = Message::ChatText {
            message_id: [1u8; 16],
            sequence: 42,
            ciphertext: vec![0xAB; 64],
            nonce: [7u8; 12],
        };
        let bytes = encode_message(&msg).unwrap();
        let decoded = decode_message(&bytes).unwrap();
        assert_eq!(decoded, msg);
    }
}
