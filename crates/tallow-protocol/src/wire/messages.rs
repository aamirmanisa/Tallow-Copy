//! Protocol message types
//!
//! All messages use postcard serialization with integer-discriminant enums.
//! No `#[serde(tag = ...)]` — postcard handles Rust enums natively.

use serde::{Deserialize, Serialize};

/// Wire protocol messages
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Message {
    /// Version negotiation request
    VersionRequest {
        /// Supported protocol versions (sorted, ascending)
        supported_versions: Vec<u32>,
    },
    /// Version negotiation response
    VersionResponse {
        /// Selected protocol version
        selected_version: u32,
    },
    /// Version negotiation failure
    VersionReject {
        /// Reason for rejection
        reason: String,
    },
    /// Room join request (relay routing)
    RoomJoin {
        /// Room ID (BLAKE3 hash of code phrase, 32 bytes)
        room_id: Vec<u8>,
        /// BLAKE3 hash of relay password. None = no auth attempted.
        password_hash: Option<Vec<u8>>,
    },
    /// Room join acknowledgment
    RoomJoined {
        /// Whether peer is already waiting in the room
        peer_present: bool,
    },
    /// Room leave
    RoomLeave,
    /// Peer arrived notification (sent by relay when second peer joins)
    PeerArrived,
    /// Peer departed notification
    PeerDeparted,
    /// File offer (sender → receiver)
    FileOffer {
        /// Transfer ID (random, unique per transfer)
        transfer_id: [u8; 16],
        /// File manifest (serialized separately)
        manifest: Vec<u8>,
    },
    /// Accept file transfer
    FileAccept {
        /// Transfer ID
        transfer_id: [u8; 16],
    },
    /// Reject file transfer
    FileReject {
        /// Transfer ID
        transfer_id: [u8; 16],
        /// Reason for rejection
        reason: String,
    },
    /// Data chunk
    Chunk {
        /// Transfer ID
        transfer_id: [u8; 16],
        /// Chunk index (0-based)
        index: u64,
        /// Total chunks (set on final chunk)
        total: Option<u64>,
        /// Encrypted chunk data
        data: Vec<u8>,
    },
    /// Chunk acknowledgment
    Ack {
        /// Transfer ID
        transfer_id: [u8; 16],
        /// Acknowledged chunk index
        index: u64,
    },
    /// Transfer complete
    TransferComplete {
        /// Transfer ID
        transfer_id: [u8; 16],
        /// BLAKE3 hash of the manifest
        hash: [u8; 32],
        /// Merkle root of chunk hashes (for integrity verification)
        merkle_root: Option<[u8; 32]>,
    },
    /// Error during transfer
    TransferError {
        /// Transfer ID
        transfer_id: [u8; 16],
        /// Error message
        error: String,
    },
    /// Exchange manifests for sync comparison
    ManifestExchange {
        /// Transfer ID
        transfer_id: [u8; 16],
        /// Serialized manifest data
        manifest: Vec<u8>,
    },
    /// Request deletion of files on the remote side
    SyncDeleteList {
        /// Transfer ID
        transfer_id: [u8; 16],
        /// Relative paths of files to delete on the remote
        paths: Vec<String>,
    },
    /// Ping (keepalive)
    Ping,
    /// Pong (keepalive response)
    Pong,
    /// Handshake initiation (sender -> receiver)
    ///
    /// Carries CPace initiator public message, KEM capability negotiation,
    /// and a random nonce for session ID binding.
    HandshakeInit {
        /// Protocol version for this handshake (2 = KEM handshake)
        protocol_version: u32,
        /// Serialized KemCapabilities (supported algorithms)
        kem_capabilities: Vec<u8>,
        /// CPace initiator public message (Ristretto255 point, 32 bytes)
        cpace_public: [u8; 32],
        /// Random nonce for session ID binding (16 bytes)
        nonce: [u8; 16],
    },
    /// Handshake response (receiver -> sender)
    ///
    /// Carries CPace responder public message, selected KEM algorithm,
    /// the receiver's ephemeral hybrid KEM public key, and a random nonce.
    HandshakeResponse {
        /// Selected KEM algorithm discriminant
        selected_kem: u8,
        /// CPace responder public message (32 bytes)
        cpace_public: [u8; 32],
        /// Serialized hybrid KEM public key
        kem_public_key: Vec<u8>,
        /// Random nonce for session ID binding (16 bytes)
        nonce: [u8; 16],
    },
    /// KEM encapsulation + sender key confirmation (sender -> receiver)
    HandshakeKem {
        /// Serialized hybrid KEM ciphertext
        kem_ciphertext: Vec<u8>,
        /// Sender's key confirmation tag (BLAKE3 keyed MAC, 32 bytes)
        confirmation: [u8; 32],
    },
    /// Handshake completion with receiver key confirmation (receiver -> sender)
    HandshakeComplete {
        /// Receiver's key confirmation tag (BLAKE3 keyed MAC, 32 bytes)
        confirmation: [u8; 32],
    },
    /// Resume information (receiver -> sender after FileAccept)
    ///
    /// Sent when the receiver has a checkpoint from a previous interrupted
    /// transfer. The sender skips chunks in the verified_chunks set.
    ResumeInfo {
        /// Transfer ID
        transfer_id: [u8; 16],
        /// BLAKE3 hash of the manifest (to verify same transfer)
        manifest_hash: [u8; 32],
        /// Set of chunk indices already verified by the receiver
        verified_chunks: Vec<u64>,
    },
    /// Handshake failure (either direction)
    ///
    /// The reason string MUST NOT distinguish PAKE failure from KEM failure
    /// to avoid oracle attacks.
    HandshakeFailed {
        /// Generic failure reason
        reason: String,
    },
    /// Encrypted chat text message
    ChatText {
        /// Unique message ID for read receipts (random 16 bytes)
        message_id: [u8; 16],
        /// Monotonic sequence number for ordering
        sequence: u64,
        /// AES-256-GCM encrypted plaintext
        ciphertext: Vec<u8>,
        /// 12-byte nonce used for encryption
        nonce: [u8; 12],
    },
    /// Typing indicator (reserved for future use)
    TypingIndicator {
        /// true = started typing, false = stopped typing
        typing: bool,
    },
    /// Read receipt acknowledging messages (reserved for future use)
    ReadReceipt {
        /// Message IDs confirmed as read
        message_ids: Vec<[u8; 16]>,
    },
    /// Graceful chat session termination
    ChatEnd,

    // --- Phase 19: Multi-Peer Room variants (DO NOT reorder; postcard ordinal) ---
    /// Multi-peer room join request
    RoomJoinMulti {
        /// Room ID (BLAKE3 hash of code phrase, 32 bytes)
        room_id: Vec<u8>,
        /// BLAKE3 hash of relay password. None = no auth attempted.
        password_hash: Option<Vec<u8>>,
        /// Requested room capacity (0 = use server default)
        requested_capacity: u8,
    },
    /// Multi-peer room joined response with peer ID assignment
    RoomJoinedMulti {
        /// This peer's assigned ID in the room
        peer_id: u8,
        /// List of already-present peer IDs
        existing_peers: Vec<u8>,
    },
    /// A new peer has joined the room (broadcast to existing peers)
    PeerJoinedRoom {
        /// The new peer's assigned ID
        peer_id: u8,
    },
    /// A peer has left the room (broadcast to remaining peers)
    PeerLeftRoom {
        /// The departing peer's ID
        peer_id: u8,
    },
    /// Targeted message envelope for multi-peer routing
    ///
    /// The relay reads `to_peer` to route and overwrites `from_peer`
    /// with the actual sender's ID (anti-spoofing). Payload is opaque
    /// E2E encrypted bytes.
    Targeted {
        /// Sender's peer ID (set/overwritten by relay)
        from_peer: u8,
        /// Target peer ID (0xFF = broadcast to all)
        to_peer: u8,
        /// Opaque payload (E2E encrypted message bytes)
        payload: Vec<u8>,
    },
    /// Room peer count response
    RoomPeerCount {
        /// Current number of peers in the room
        count: u8,
        /// Room capacity
        capacity: u8,
    },

    // --- Phase 20: P2P Direct signaling variants (DO NOT reorder; postcard ordinal) ---
    /// Candidate address for P2P direct connection attempt
    CandidateOffer {
        /// Candidate type: 0 = host, 1 = server-reflexive (STUN), 2 = UPnP
        candidate_type: u8,
        /// Socket address encoded as bytes: 6 bytes (IPv4 u32 BE + port u16 BE) or 18 bytes (IPv6)
        addr: Vec<u8>,
        /// Priority (higher = preferred). Host=100, SRFLX=50, UPnP=30.
        priority: u32,
    },
    /// All candidates have been sent; peer may begin connection attempts
    CandidatesDone,
    /// Direct P2P connection established -- notify relay to stop forwarding
    DirectConnected,
    /// Direct P2P connection failed -- continue via relay
    DirectFailed,

    // --- Feature 35: Per-file accept/reject (DO NOT reorder; postcard ordinal) ---
    /// Receiver's per-file selection (sent after FileOffer, before chunks).
    ///
    /// Contains the indices of files from the manifest that the receiver
    /// wants to receive. If all indices are selected, the full transfer
    /// proceeds as normal (backward-compatible). Sent instead of FileAccept
    /// when the receiver uses `--per-file` mode.
    FileSelection {
        /// Transfer ID
        transfer_id: [u8; 16],
        /// Indices of files from the manifest that the receiver wants (0-based)
        selected_indices: Vec<u32>,
    },

    // --- Device Discovery: Presence variants (DO NOT reorder; postcard ordinal) ---

    /// Announce device presence (browser → relay)
    PresenceAnnounce {
        /// User-visible device name (sanitized, max 64 chars)
        alias: String,
        /// Device type: "desktop", "mobile", "tablet"
        device_type: String,
        /// BLAKE3 fingerprint of identity (8 hex chars, truncated)
        fingerprint: String,
    },

    /// Full list of nearby peers (relay → browser, sent on join)
    NearbyPeers {
        /// All currently online peers on the same network
        peers: Vec<PeerPresence>,
    },

    /// Single peer came online (relay → browser, incremental update)
    PeerOnline {
        /// The peer that just connected
        peer: PeerPresence,
    },

    /// Single peer went offline (relay → browser, incremental update)
    PeerOffline {
        /// Fingerprint of the peer that disconnected
        fingerprint: String,
    },

    // --- Phase 23: WebRTC Browser P2P signaling (DO NOT reorder; postcard ordinal) ---

    /// WebRTC SDP offer (initiator -> responder, encrypted with session key)
    /// Sent over existing WebSocket after KEM handshake completes.
    /// The relay forwards this opaquely (just bytes).
    WebRtcOffer {
        /// AES-256-GCM encrypted SDP offer JSON
        encrypted_sdp: Vec<u8>,
        /// 12-byte nonce used for encryption
        nonce: [u8; 12],
    },

    /// WebRTC SDP answer (responder -> initiator, encrypted with session key)
    WebRtcAnswer {
        /// AES-256-GCM encrypted SDP answer JSON
        encrypted_sdp: Vec<u8>,
        /// 12-byte nonce used for encryption
        nonce: [u8; 12],
    },

    /// WebRTC ICE candidate (either direction, encrypted with session key)
    /// Trickled as candidates are discovered. Null candidate signals end-of-candidates.
    WebRtcIceCandidate {
        /// AES-256-GCM encrypted ICE candidate JSON (null = end-of-candidates)
        encrypted_candidate: Vec<u8>,
        /// 12-byte nonce used for encryption
        nonce: [u8; 12],
    },

    // --- Phase 24: Rich Chat variants (DO NOT reorder; postcard ordinal) ---

    /// Emoji reaction on a chat message.
    ///
    /// The reaction content (emoji string) is encrypted with domain-separated
    /// AAD (`tallow-reaction-v1`) to prevent nonce collision with chat text.
    /// `is_add` toggles between adding and removing a reaction.
    ChatReaction {
        /// Message ID of the message being reacted to (16 bytes)
        target_message_id: [u8; 16],
        /// AES-256-GCM encrypted reaction (emoji string)
        encrypted_reaction: Vec<u8>,
        /// 12-byte nonce used for encryption
        nonce: [u8; 12],
        /// true = add reaction, false = remove reaction
        is_add: bool,
    },

    /// Edit a previously sent chat message.
    ///
    /// The new content is encrypted with domain-separated AAD (`tallow-edit-v1`).
    /// `edit_version` is a monotonically increasing counter to order edits.
    ChatEdit {
        /// Message ID of the message being edited (16 bytes)
        target_message_id: [u8; 16],
        /// AES-256-GCM encrypted replacement content
        encrypted_content: Vec<u8>,
        /// 12-byte nonce used for encryption
        nonce: [u8; 12],
        /// Edit version counter (1, 2, 3, ...)
        edit_version: u32,
    },

    /// Delete a previously sent chat message (for everyone).
    ///
    /// The receiving side replaces the message with a "message removed" placeholder.
    ChatDelete {
        /// Message ID of the message to delete (16 bytes)
        target_message_id: [u8; 16],
    },

    /// Voice message with encrypted metadata.
    ///
    /// Audio is encrypted with domain-separated AAD (`tallow-voice-v1`).
    /// Duration and waveform are encrypted inside `encrypted_metadata`
    /// (JSON: `{"d":duration_ms,"w":[...waveform]}`) with AAD `tallow-voice-v1`.
    VoiceMessage {
        /// Unique message ID (16 bytes)
        message_id: [u8; 16],
        /// Monotonic sequence number for ordering
        sequence: u64,
        /// AES-256-GCM encrypted audio data
        encrypted_audio: Vec<u8>,
        /// 12-byte nonce used for encryption
        nonce: [u8; 12],
        /// Duration of the voice message in milliseconds (zero — real value in encrypted_metadata)
        duration_ms: u32,
        /// Low-resolution amplitude waveform (empty — real value in encrypted_metadata)
        waveform: Vec<u8>,
        /// AES-256-GCM encrypted metadata JSON (duration + waveform)
        #[serde(default)]
        encrypted_metadata: Vec<u8>,
        /// 12-byte nonce for metadata encryption
        #[serde(default)]
        metadata_nonce: [u8; 12],
    },

    /// Media attachment (image or video) in chat.
    ///
    /// Media data is encrypted with domain-separated AAD (`tallow-media-v1`).
    /// MIME type, width, and height are encrypted inside `encrypted_metadata`
    /// (JSON: `{"m":"mime","w":width,"h":height}`) with AAD `tallow-media-v1`.
    MediaAttachment {
        /// Unique message ID (16 bytes)
        message_id: [u8; 16],
        /// Monotonic sequence number for ordering
        sequence: u64,
        /// AES-256-GCM encrypted media data
        encrypted_data: Vec<u8>,
        /// 12-byte nonce used for encryption
        nonce: [u8; 12],
        /// MIME type (empty string — real value in encrypted_metadata)
        mime_type: String,
        /// Width in pixels (zero — real value in encrypted_metadata)
        width: u32,
        /// Height in pixels (zero — real value in encrypted_metadata)
        height: u32,
        /// AES-256-GCM encrypted metadata JSON (mime_type + dimensions)
        #[serde(default)]
        encrypted_metadata: Vec<u8>,
        /// 12-byte nonce for metadata encryption
        #[serde(default)]
        metadata_nonce: [u8; 12],
    },

    /// Set or clear the disappearing message timer for a chat.
    ///
    /// The duration is encrypted inside `encrypted_data` with AAD `tallow-chat-v1`.
    /// `duration_secs` is always 0 on the wire — real value in encrypted payload.
    DisappearingTimer {
        /// Timer duration in seconds (zero — real value in encrypted_data)
        duration_secs: u32,
        /// AES-256-GCM encrypted duration (4-byte LE u32)
        #[serde(default)]
        encrypted_data: Vec<u8>,
        /// 12-byte nonce for encryption
        #[serde(default)]
        nonce: [u8; 12],
    },

    /// Poll message for in-chat voting.
    ///
    /// The poll content (question and options) is encrypted with
    /// domain-separated AAD (`tallow-poll-v1`). The `multi_select` flag
    /// is encrypted inside `encrypted_metadata` with AAD `tallow-poll-v1`.
    ChatPoll {
        /// Unique message ID (16 bytes)
        message_id: [u8; 16],
        /// Monotonic sequence number for ordering
        sequence: u64,
        /// AES-256-GCM encrypted poll JSON (question + options + multi_select)
        encrypted_poll: Vec<u8>,
        /// 12-byte nonce used for encryption
        nonce: [u8; 12],
        /// Whether multiple options can be selected (false — real value in encrypted_poll JSON)
        multi_select: bool,
    },

    /// Vote on a poll.
    ///
    /// The vote content (selected option indices) is encrypted with
    /// domain-separated AAD (`tallow-poll-v1`).
    ChatPollVote {
        /// Message ID of the poll being voted on (16 bytes)
        target_message_id: [u8; 16],
        /// AES-256-GCM encrypted vote data (selected option indices)
        encrypted_vote: Vec<u8>,
        /// 12-byte nonce used for encryption
        nonce: [u8; 12],
    },

    /// Link preview metadata for a URL shared in chat.
    ///
    /// Generated client-side and encrypted with domain-separated AAD
    /// (`tallow-linkpreview-v1`). Contains title, description, thumbnail.
    LinkPreview {
        /// Message ID of the message containing the URL (16 bytes)
        target_message_id: [u8; 16],
        /// AES-256-GCM encrypted preview metadata JSON
        encrypted_metadata: Vec<u8>,
        /// 12-byte nonce used for encryption
        nonce: [u8; 12],
    },

    /// Request the peer to securely destroy all chat data for this session.
    ///
    /// On receipt, the peer MUST delete all messages, media, and metadata
    /// from IndexedDB and clear in-memory state. No acknowledgment is sent;
    /// the sender destroys their own copy independently.
    ChatDestroy,

    /// Offer metadata for a chunked media message (chat or clipboard).
    ///
    /// Sent before the first `MediaChunkData`. The receiver uses this to
    /// allocate assembly state and pre-render a placeholder with correct
    /// aspect ratio. The `message_id` is shared across all chunks.
    MediaChunkOffer {
        /// Unique message ID (16 bytes) — same across all chunks
        message_id: [u8; 16],
        /// Monotonic sequence number for ordering
        sequence: u64,
        /// Total number of chunks that will follow
        total_chunks: u64,
        /// Original file size in bytes (zero on wire — real value in encrypted_metadata)
        total_size: u64,
        /// MIME type (empty on wire — real value in encrypted_metadata)
        mime_type: String,
        /// Width in pixels (zero on wire — real value in encrypted_metadata)
        width: u32,
        /// Height in pixels (zero on wire — real value in encrypted_metadata)
        height: u32,
        /// Original filename (empty on wire — real value in encrypted_metadata)
        file_name: String,
        /// AES-256-GCM encrypted metadata JSON: {"m":"mime","w":width,"h":height,"f":"filename","s":total_size}
        #[serde(default)]
        encrypted_metadata: Vec<u8>,
        /// 12-byte nonce for metadata encryption
        #[serde(default)]
        metadata_nonce: [u8; 12],
    },

    /// One encrypted chunk of a chunked media message.
    ///
    /// Each chunk is independently encrypted with domain-separated AAD
    /// (`tallow-media-v1`). The receiver collects all chunks by `message_id`
    /// and assembles after receiving `total_chunks` pieces.
    MediaChunkData {
        /// Message ID matching the `MediaChunkOffer` (16 bytes)
        message_id: [u8; 16],
        /// Zero-based chunk index
        index: u64,
        /// AES-256-GCM encrypted chunk data (~256 KiB + 16-byte tag)
        encrypted_data: Vec<u8>,
        /// 12-byte nonce used for this chunk's encryption
        nonce: [u8; 12],
    },

    // ── Phase: Distributed Browser Pool ──

    /// Request a browser session from a remote node.
    PoolAcquireRequest {
        requester_node: String,
        session_id_prefix: String,
    },
    /// Response with allocated session.
    PoolAcquireResponse {
        session_id: String,
        internal_session_id: String,
        browser_index: u32,
    },
    /// Release a remote session.
    PoolReleaseRequest {
        session_id: String,
    },
    /// Forward a CDP command to a remote browser.
    DistributedCdpCommand {
        session_id: String,
        rpc_id: u64,
        method: String,
        params: Option<Vec<u8>>,
    },
    /// Response from a remote CDP command.
    DistributedCdpResponse {
        rpc_id: u64,
        result: Option<Vec<u8>>,
        error: Option<String>,
    },
    /// Heartbeat from a node reporting its pool status.
    PoolHealthReport {
        node_id: String,
        active_browsers: u32,
        idle_browsers: u32,
        max_browsers: u32,
        timestamp: u64,
    },
    /// Notify that a session has expired.
    SessionExpired {
        session_id: String,
    },
}

/// Presence information for a nearby device.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PeerPresence {
    /// User-visible device name
    pub alias: String,
    /// Device type: "desktop", "mobile", "tablet"
    pub device_type: String,
    /// 8-char hex fingerprint
    pub fingerprint: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_message_roundtrip_all_variants() {
        let messages = vec![
            Message::VersionRequest {
                supported_versions: vec![1, 2],
            },
            Message::VersionResponse {
                selected_version: 1,
            },
            Message::VersionReject {
                reason: "unsupported".to_string(),
            },
            Message::RoomJoin {
                room_id: vec![0u8; 32],
                password_hash: Some(vec![0xAB; 32]),
            },
            Message::RoomJoin {
                room_id: vec![0u8; 32],
                password_hash: None,
            },
            Message::RoomJoined { peer_present: true },
            Message::RoomLeave,
            Message::PeerArrived,
            Message::PeerDeparted,
            Message::FileOffer {
                transfer_id: [1u8; 16],
                manifest: vec![0, 1, 2, 3],
            },
            Message::FileAccept {
                transfer_id: [1u8; 16],
            },
            Message::FileReject {
                transfer_id: [1u8; 16],
                reason: "too large".to_string(),
            },
            Message::Chunk {
                transfer_id: [1u8; 16],
                index: 42,
                total: Some(100),
                data: vec![0xDE, 0xAD, 0xBE, 0xEF],
            },
            Message::Ack {
                transfer_id: [1u8; 16],
                index: 42,
            },
            Message::TransferComplete {
                transfer_id: [1u8; 16],
                hash: [0xABu8; 32],
                merkle_root: None,
            },
            Message::TransferComplete {
                transfer_id: [1u8; 16],
                hash: [0xABu8; 32],
                merkle_root: Some([0xCDu8; 32]),
            },
            Message::TransferError {
                transfer_id: [1u8; 16],
                error: "disk full".to_string(),
            },
            Message::ManifestExchange {
                transfer_id: [2u8; 16],
                manifest: vec![10, 20, 30, 40],
            },
            Message::SyncDeleteList {
                transfer_id: [2u8; 16],
                paths: vec!["old/file.txt".to_string(), "removed.log".to_string()],
            },
            Message::ResumeInfo {
                transfer_id: [3u8; 16],
                manifest_hash: [0xFFu8; 32],
                verified_chunks: vec![0, 1, 5, 10],
            },
            Message::Ping,
            Message::Pong,
            Message::HandshakeInit {
                protocol_version: 2,
                kem_capabilities: vec![0, 1, 2],
                cpace_public: [0xAA; 32],
                nonce: [0xBB; 16],
            },
            Message::HandshakeResponse {
                selected_kem: 2,
                cpace_public: [0xCC; 32],
                kem_public_key: vec![0xDD; 128],
                nonce: [0xEE; 16],
            },
            Message::HandshakeKem {
                kem_ciphertext: vec![0xFF; 256],
                confirmation: [0x11; 32],
            },
            Message::HandshakeComplete {
                confirmation: [0x22; 32],
            },
            Message::HandshakeFailed {
                reason: "handshake failed".to_string(),
            },
            Message::ChatText {
                message_id: [0xAA; 16],
                sequence: 1,
                ciphertext: vec![0xDE, 0xAD],
                nonce: [0xBB; 12],
            },
            Message::TypingIndicator { typing: true },
            Message::TypingIndicator { typing: false },
            Message::ReadReceipt {
                message_ids: vec![[0xCC; 16], [0xDD; 16]],
            },
            Message::ChatEnd,
            // Phase 19: Multi-peer variants
            Message::RoomJoinMulti {
                room_id: vec![0u8; 32],
                password_hash: Some(vec![0xAB; 32]),
                requested_capacity: 10,
            },
            Message::RoomJoinMulti {
                room_id: vec![0u8; 32],
                password_hash: None,
                requested_capacity: 0,
            },
            Message::RoomJoinedMulti {
                peer_id: 0,
                existing_peers: vec![],
            },
            Message::RoomJoinedMulti {
                peer_id: 3,
                existing_peers: vec![0, 1, 2],
            },
            Message::PeerJoinedRoom { peer_id: 5 },
            Message::PeerLeftRoom { peer_id: 2 },
            Message::Targeted {
                from_peer: 0,
                to_peer: 1,
                payload: vec![0xDE, 0xAD],
            },
            Message::Targeted {
                from_peer: 0,
                to_peer: 0xFF,
                payload: vec![],
            },
            Message::RoomPeerCount {
                count: 5,
                capacity: 10,
            },
            // Phase 20: P2P Direct signaling variants
            Message::CandidateOffer {
                candidate_type: 0,
                addr: vec![192, 168, 1, 42, 0x1F, 0x90],
                priority: 100,
            },
            Message::CandidateOffer {
                candidate_type: 1,
                addr: vec![],
                priority: 50,
            },
            Message::CandidatesDone,
            Message::DirectConnected,
            Message::DirectFailed,
            // Feature 35: Per-file selection
            Message::FileSelection {
                transfer_id: [1u8; 16],
                selected_indices: vec![0, 2, 5],
            },
            Message::FileSelection {
                transfer_id: [2u8; 16],
                selected_indices: vec![],
            },
            // Device Discovery: Presence
            Message::PresenceAnnounce {
                alias: "User's Laptop".into(),
                device_type: "desktop".into(),
                fingerprint: "a7f3c91e".into(),
            },
            Message::NearbyPeers {
                peers: vec![PeerPresence {
                    alias: "iPhone".into(),
                    device_type: "mobile".into(),
                    fingerprint: "b2e4d8f1".into(),
                }],
            },
            Message::PeerOnline {
                peer: PeerPresence {
                    alias: "Mac".into(),
                    device_type: "desktop".into(),
                    fingerprint: "c3f5e9a2".into(),
                },
            },
            Message::PeerOffline {
                fingerprint: "d4a6b7c3".into(),
            },
            // Phase 23: WebRTC Browser P2P signaling
            Message::WebRtcOffer {
                encrypted_sdp: vec![0xDE, 0xAD, 0xBE, 0xEF],
                nonce: [0xAA; 12],
            },
            Message::WebRtcAnswer {
                encrypted_sdp: vec![0xCA, 0xFE],
                nonce: [0xBB; 12],
            },
            Message::WebRtcIceCandidate {
                encrypted_candidate: vec![0x01, 0x02, 0x03],
                nonce: [0xCC; 12],
            },
            Message::WebRtcIceCandidate {
                encrypted_candidate: vec![], // end-of-candidates
                nonce: [0x00; 12],
            },
            // Phase 24: Rich Chat variants
            Message::ChatReaction {
                target_message_id: [0xAA; 16],
                encrypted_reaction: vec![0xDE, 0xAD],
                nonce: [0xBB; 12],
                is_add: true,
            },
            Message::ChatReaction {
                target_message_id: [0xCC; 16],
                encrypted_reaction: vec![],
                nonce: [0x00; 12],
                is_add: false,
            },
            Message::ChatEdit {
                target_message_id: [0xAA; 16],
                encrypted_content: vec![0xCA, 0xFE],
                nonce: [0xBB; 12],
                edit_version: 1,
            },
            Message::ChatDelete {
                target_message_id: [0xDD; 16],
            },
            Message::VoiceMessage {
                message_id: [0xAA; 16],
                sequence: 42,
                encrypted_audio: vec![0x01, 0x02, 0x03],
                nonce: [0xBB; 12],
                duration_ms: 0,
                waveform: vec![],
                encrypted_metadata: vec![0xEE; 32],
                metadata_nonce: [0xDD; 12],
            },
            Message::MediaAttachment {
                message_id: [0xAA; 16],
                sequence: 7,
                encrypted_data: vec![0xFF; 64],
                nonce: [0xBB; 12],
                mime_type: String::new(),
                width: 0,
                height: 0,
                encrypted_metadata: vec![0xEE; 24],
                metadata_nonce: [0xDD; 12],
            },
            Message::DisappearingTimer {
                duration_secs: 0,
                encrypted_data: vec![0xAB; 20],
                nonce: [0xCC; 12],
            },
            Message::DisappearingTimer {
                duration_secs: 0,
                encrypted_data: vec![],
                nonce: [0x00; 12],
            },
            Message::ChatPoll {
                message_id: [0xAA; 16],
                sequence: 3,
                encrypted_poll: vec![0xDE, 0xAD],
                nonce: [0xBB; 12],
                multi_select: false,
            },
            Message::ChatPollVote {
                target_message_id: [0xAA; 16],
                encrypted_vote: vec![0x01],
                nonce: [0xCC; 12],
            },
            Message::LinkPreview {
                target_message_id: [0xAA; 16],
                encrypted_metadata: vec![0xDE, 0xAD, 0xBE, 0xEF],
                nonce: [0xDD; 12],
            },
            Message::ChatDestroy,
            // Chunked media transfer
            Message::MediaChunkOffer {
                message_id: [0xAA; 16],
                sequence: 5,
                total_chunks: 10,
                total_size: 0,
                mime_type: String::new(),
                width: 0,
                height: 0,
                file_name: String::new(),
                encrypted_metadata: vec![0xEE; 48],
                metadata_nonce: [0xDD; 12],
            },
            Message::MediaChunkOffer {
                message_id: [0xBB; 16],
                sequence: 6,
                total_chunks: 1,
                total_size: 0,
                mime_type: String::new(),
                width: 0,
                height: 0,
                file_name: String::new(),
                encrypted_metadata: vec![0xEE; 16],
                metadata_nonce: [0xCC; 12],
            },
            Message::MediaChunkData {
                message_id: [0xAA; 16],
                index: 0,
                encrypted_data: vec![0xFF; 256],
                nonce: [0xCC; 12],
            },
            Message::MediaChunkData {
                message_id: [0xAA; 16],
                index: 9,
                encrypted_data: vec![],
                nonce: [0x00; 12],
            },
            // Phase: Distributed Browser Pool
            Message::PoolAcquireRequest {
                requester_node: "node-1".to_string(),
                session_id_prefix: "prefix-".to_string(),
            },
            Message::PoolAcquireResponse {
                session_id: "sess-123".to_string(),
                internal_session_id: "internal-456".to_string(),
                browser_index: 2,
            },
            Message::PoolReleaseRequest {
                session_id: "sess-123".to_string(),
            },
            Message::DistributedCdpCommand {
                session_id: "sess-123".to_string(),
                rpc_id: 42,
                method: "Page.navigate".to_string(),
                params: Some(vec![0xDE, 0xAD]),
            },
            Message::DistributedCdpCommand {
                session_id: "sess-123".to_string(),
                rpc_id: 43,
                method: "DOM.getDocument".to_string(),
                params: None,
            },
            Message::DistributedCdpResponse {
                rpc_id: 42,
                result: Some(vec![0xCA, 0xFE]),
                error: None,
            },
            Message::DistributedCdpResponse {
                rpc_id: 43,
                result: None,
                error: Some("not found".to_string()),
            },
            Message::PoolHealthReport {
                node_id: "node-2".to_string(),
                active_browsers: 3,
                idle_browsers: 1,
                max_browsers: 4,
                timestamp: 1234567890,
            },
            Message::SessionExpired {
                session_id: "sess-old".to_string(),
            },
        ];

        for msg in &messages {
            let bytes = postcard::to_stdvec(msg).expect("encode should succeed");
            let decoded: Message = postcard::from_bytes(&bytes).expect("decode should succeed");
            assert_eq!(&decoded, msg, "round-trip failed for {:?}", msg);
        }
    }

    #[test]
    fn test_message_compact_encoding() {
        // Ping should be very small (just a discriminant byte)
        let bytes = postcard::to_stdvec(&Message::Ping).unwrap();
        assert!(
            bytes.len() <= 2,
            "Ping should be compact, got {} bytes",
            bytes.len()
        );
    }

    #[test]
    fn test_chat_message_roundtrips() {
        let messages = vec![
            Message::ChatText {
                message_id: [0xAA; 16],
                sequence: 0,
                ciphertext: vec![0xDE, 0xAD, 0xBE, 0xEF],
                nonce: [0xBB; 12],
            },
            Message::ChatText {
                message_id: [0xFF; 16],
                sequence: u64::MAX,
                ciphertext: vec![],
                nonce: [0x00; 12],
            },
            Message::TypingIndicator { typing: true },
            Message::TypingIndicator { typing: false },
            Message::ReadReceipt {
                message_ids: vec![],
            },
            Message::ReadReceipt {
                message_ids: vec![[0x11; 16], [0x22; 16], [0x33; 16]],
            },
            Message::ChatEnd,
        ];

        for msg in &messages {
            let bytes = postcard::to_stdvec(msg).expect("encode");
            let decoded: Message = postcard::from_bytes(&bytes).expect("decode");
            assert_eq!(&decoded, msg);
        }
    }

    #[test]
    fn test_chat_end_compact() {
        // ChatEnd should be very small (just a discriminant byte), like Ping
        let bytes = postcard::to_stdvec(&Message::ChatEnd).unwrap();
        assert!(
            bytes.len() <= 2,
            "ChatEnd should be compact, got {} bytes",
            bytes.len()
        );
    }

    #[test]
    fn test_discriminant_stability_chat_end() {
        // ChatEnd was the last variant before Phase 19 additions.
        // Its encoded discriminant must not change when new variants are appended.
        let bytes = postcard::to_stdvec(&Message::ChatEnd).unwrap();
        // ChatEnd is variant index 28 (0-indexed). Postcard encodes this as varint 28.
        assert_eq!(bytes[0], 28, "ChatEnd discriminant must remain 28");
    }

    /// Verify a Targeted message can carry an inner ChatText through
    /// nested postcard serialization (the multi-peer envelope pattern).
    #[test]
    fn test_targeted_with_inner_chat_text() {
        let inner = Message::ChatText {
            message_id: [0xAA; 16],
            sequence: 5,
            ciphertext: vec![0xDE, 0xAD, 0xBE, 0xEF],
            nonce: [0xBB; 12],
        };
        let inner_bytes = postcard::to_stdvec(&inner).unwrap();

        let targeted = Message::Targeted {
            from_peer: 0,
            to_peer: 1,
            payload: inner_bytes,
        };

        let encoded = postcard::to_stdvec(&targeted).unwrap();
        let decoded: Message = postcard::from_bytes(&encoded).unwrap();

        if let Message::Targeted {
            from_peer,
            to_peer,
            payload,
        } = decoded
        {
            assert_eq!(from_peer, 0);
            assert_eq!(to_peer, 1);
            let inner_decoded: Message = postcard::from_bytes(&payload).unwrap();
            assert_eq!(inner_decoded, inner);
        } else {
            panic!("Expected Targeted");
        }
    }

    /// Verify pre-Phase-19 variants still round-trip correctly after
    /// appending the new multi-peer variants (backward compatibility).
    #[test]
    fn test_old_variants_stable_after_phase19() {
        let old_messages = vec![
            Message::Ping,
            Message::Pong,
            Message::RoomJoin {
                room_id: vec![0; 32],
                password_hash: None,
            },
            Message::RoomJoined { peer_present: true },
            Message::ChatEnd,
            Message::ChatText {
                message_id: [0xAA; 16],
                sequence: 1,
                ciphertext: vec![0xDE, 0xAD],
                nonce: [0xBB; 12],
            },
            Message::HandshakeInit {
                protocol_version: 1,
                kem_capabilities: vec![0],
                cpace_public: [0xCC; 32],
                nonce: [0xDD; 16],
            },
        ];
        for msg in &old_messages {
            let bytes = postcard::to_stdvec(msg).unwrap();
            let decoded: Message = postcard::from_bytes(&bytes).unwrap();
            assert_eq!(&decoded, msg, "backward compat failed for {:?}", msg);
        }
    }

    #[test]
    fn test_discriminant_stability_p2p_variants() {
        // RoomPeerCount was variant index 34 (the last pre-Phase-20 variant).
        // CandidateOffer must be 35, CandidatesDone 36, DirectConnected 37, DirectFailed 38.
        let bytes = postcard::to_stdvec(&Message::CandidateOffer {
            candidate_type: 0,
            addr: vec![],
            priority: 0,
        })
        .unwrap();
        assert_eq!(bytes[0], 35, "CandidateOffer discriminant must be 35");

        let bytes = postcard::to_stdvec(&Message::CandidatesDone).unwrap();
        assert_eq!(bytes[0], 36, "CandidatesDone discriminant must be 36");

        let bytes = postcard::to_stdvec(&Message::DirectConnected).unwrap();
        assert_eq!(bytes[0], 37, "DirectConnected discriminant must be 37");

        let bytes = postcard::to_stdvec(&Message::DirectFailed).unwrap();
        assert_eq!(bytes[0], 38, "DirectFailed discriminant must be 38");
    }

    /// Verify all P2P signaling message variants round-trip correctly through postcard
    #[test]
    fn test_p2p_message_roundtrip() {
        let msgs = vec![
            Message::CandidateOffer {
                candidate_type: 0,
                addr: vec![192, 168, 1, 42, 0x1F, 0x90], // 192.168.1.42:8080
                priority: 100,
            },
            Message::CandidateOffer {
                candidate_type: 1,
                addr: vec![8, 8, 8, 8, 0x11, 0x51], // 8.8.8.8:4433
                priority: 50,
            },
            Message::CandidateOffer {
                candidate_type: 2,
                addr: vec![10, 0, 0, 1, 0x00, 0x50], // 10.0.0.1:80
                priority: 30,
            },
            Message::CandidatesDone,
            Message::DirectConnected,
            Message::DirectFailed,
        ];

        for msg in &msgs {
            let bytes = postcard::to_stdvec(msg).unwrap();
            let decoded: Message = postcard::from_bytes(&bytes).unwrap();
            assert_eq!(&decoded, msg, "P2P round-trip failed for {:?}", msg);
        }
    }

    /// Verify pre-Phase-20 variants are unchanged after appending P2P variants
    #[test]
    fn test_old_variants_stable_after_phase20() {
        let old_messages = vec![
            Message::Ping,
            Message::Pong,
            Message::ChatEnd,
            Message::RoomJoinMulti {
                room_id: vec![0; 32],
                password_hash: None,
                requested_capacity: 5,
            },
            Message::RoomPeerCount {
                count: 3,
                capacity: 10,
            },
            Message::HandshakeInit {
                protocol_version: 1,
                kem_capabilities: vec![0],
                cpace_public: [0xCC; 32],
                nonce: [0xDD; 16],
            },
            Message::FileOffer {
                transfer_id: [1u8; 16],
                manifest: vec![0, 1, 2, 3],
            },
        ];
        for msg in &old_messages {
            let bytes = postcard::to_stdvec(msg).unwrap();
            let decoded: Message = postcard::from_bytes(&bytes).unwrap();
            assert_eq!(
                &decoded, msg,
                "backward compat failed after Phase 20 for {:?}",
                msg
            );
        }
    }

    /// Verify CandidateOffer with empty addr round-trips (edge case)
    #[test]
    fn test_candidate_offer_empty_addr() {
        let msg = Message::CandidateOffer {
            candidate_type: 0,
            addr: vec![],
            priority: 0,
        };
        let bytes = postcard::to_stdvec(&msg).unwrap();
        let decoded: Message = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(decoded, msg);
    }

    /// Verify CandidateOffer with IPv6-sized addr (18 bytes) round-trips
    #[test]
    fn test_candidate_offer_ipv6_addr() {
        let msg = Message::CandidateOffer {
            candidate_type: 0,
            addr: vec![
                0x20, 0x01, 0x0d, 0xb8, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
                0x00, 0x01, 0x11, 0x51,
            ],
            priority: 100,
        };
        let bytes = postcard::to_stdvec(&msg).unwrap();
        let decoded: Message = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(decoded, msg);
    }

    /// Verify a Targeted broadcast (to_peer = 0xFF) with inner ChatEnd.
    #[test]
    fn test_targeted_broadcast_chat_end() {
        let inner = Message::ChatEnd;
        let inner_bytes = postcard::to_stdvec(&inner).unwrap();

        let broadcast = Message::Targeted {
            from_peer: 2,
            to_peer: 0xFF,
            payload: inner_bytes,
        };

        let encoded = postcard::to_stdvec(&broadcast).unwrap();
        let decoded: Message = postcard::from_bytes(&encoded).unwrap();

        if let Message::Targeted {
            from_peer,
            to_peer,
            payload,
        } = decoded
        {
            assert_eq!(from_peer, 2);
            assert_eq!(to_peer, 0xFF);
            let inner_decoded: Message = postcard::from_bytes(&payload).unwrap();
            assert_eq!(inner_decoded, Message::ChatEnd);
        } else {
            panic!("Expected Targeted");
        }
    }

    // --- Feature 35: FileSelection tests ---

    #[test]
    fn test_file_selection_roundtrip() {
        let messages = vec![
            Message::FileSelection {
                transfer_id: [0xAA; 16],
                selected_indices: vec![0, 1, 2, 3],
            },
            Message::FileSelection {
                transfer_id: [0xBB; 16],
                selected_indices: vec![],
            },
            Message::FileSelection {
                transfer_id: [0xCC; 16],
                selected_indices: vec![0],
            },
            Message::FileSelection {
                transfer_id: [0xDD; 16],
                selected_indices: vec![u32::MAX],
            },
        ];

        for msg in &messages {
            let bytes = postcard::to_stdvec(msg).unwrap();
            let decoded: Message = postcard::from_bytes(&bytes).unwrap();
            assert_eq!(
                &decoded, msg,
                "FileSelection round-trip failed for {:?}",
                msg
            );
        }
    }

    #[test]
    fn test_discriminant_stability_file_selection() {
        // FileSelection is the variant after DirectFailed (index 38).
        // It must be discriminant 39.
        let bytes = postcard::to_stdvec(&Message::FileSelection {
            transfer_id: [0; 16],
            selected_indices: vec![],
        })
        .unwrap();
        assert_eq!(bytes[0], 39, "FileSelection discriminant must be 39");
    }

    #[test]
    fn test_old_variants_stable_after_file_selection() {
        // Verify that appending FileSelection does not shift existing discriminants
        let old_messages = vec![
            Message::Ping,
            Message::Pong,
            Message::ChatEnd,
            Message::DirectFailed,
            Message::FileOffer {
                transfer_id: [1u8; 16],
                manifest: vec![0, 1, 2, 3],
            },
            Message::FileAccept {
                transfer_id: [1u8; 16],
            },
        ];
        for msg in &old_messages {
            let bytes = postcard::to_stdvec(msg).unwrap();
            let decoded: Message = postcard::from_bytes(&bytes).unwrap();
            assert_eq!(
                &decoded, msg,
                "backward compat failed after FileSelection for {:?}",
                msg
            );
        }
    }

    // --- Device Discovery: Presence tests ---

    #[test]
    fn test_presence_announce_roundtrip() {
        let msg = Message::PresenceAnnounce {
            alias: "User's Laptop".into(),
            device_type: "desktop".into(),
            fingerprint: "a7f3c91e".into(),
        };
        let bytes = postcard::to_stdvec(&msg).unwrap();
        let decoded: Message = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(&decoded, &msg);
    }

    #[test]
    fn test_nearby_peers_roundtrip() {
        let msg = Message::NearbyPeers {
            peers: vec![
                PeerPresence {
                    alias: "iPhone".into(),
                    device_type: "mobile".into(),
                    fingerprint: "b2e4d8f1".into(),
                },
                PeerPresence {
                    alias: "Work PC".into(),
                    device_type: "desktop".into(),
                    fingerprint: "c3f5e9a2".into(),
                },
            ],
        };
        let bytes = postcard::to_stdvec(&msg).unwrap();
        let decoded: Message = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(&decoded, &msg);
    }

    #[test]
    fn test_peer_online_offline_roundtrip() {
        let online = Message::PeerOnline {
            peer: PeerPresence {
                alias: "Android Phone".into(),
                device_type: "mobile".into(),
                fingerprint: "d4a6b7c3".into(),
            },
        };
        let offline = Message::PeerOffline {
            fingerprint: "d4a6b7c3".into(),
        };
        for msg in [&online, &offline] {
            let bytes = postcard::to_stdvec(msg).unwrap();
            let decoded: Message = postcard::from_bytes(&bytes).unwrap();
            assert_eq!(&decoded, msg);
        }
    }

    #[test]
    fn test_discriminant_stability_presence() {
        // PresenceAnnounce is the variant after FileSelection (39).
        // It must be discriminant 40.
        let bytes = postcard::to_stdvec(&Message::PresenceAnnounce {
            alias: String::new(),
            device_type: String::new(),
            fingerprint: String::new(),
        })
        .unwrap();
        assert_eq!(bytes[0], 40, "PresenceAnnounce discriminant must be 40");

        // NearbyPeers = 41
        let bytes = postcard::to_stdvec(&Message::NearbyPeers { peers: vec![] }).unwrap();
        assert_eq!(bytes[0], 41, "NearbyPeers discriminant must be 41");

        // PeerOnline = 42
        let bytes = postcard::to_stdvec(&Message::PeerOnline {
            peer: PeerPresence {
                alias: String::new(),
                device_type: String::new(),
                fingerprint: String::new(),
            },
        })
        .unwrap();
        assert_eq!(bytes[0], 42, "PeerOnline discriminant must be 42");

        // PeerOffline = 43
        let bytes = postcard::to_stdvec(&Message::PeerOffline {
            fingerprint: String::new(),
        })
        .unwrap();
        assert_eq!(bytes[0], 43, "PeerOffline discriminant must be 43");
    }

    #[test]
    fn test_old_variants_stable_after_presence() {
        // Verify that appending presence variants does not shift existing discriminants
        let old_messages = vec![
            Message::Ping,
            Message::Pong,
            Message::ChatEnd,
            Message::DirectFailed,
            Message::FileSelection {
                transfer_id: [0; 16],
                selected_indices: vec![1, 2],
            },
        ];
        for msg in &old_messages {
            let bytes = postcard::to_stdvec(msg).unwrap();
            let decoded: Message = postcard::from_bytes(&bytes).unwrap();
            assert_eq!(
                &decoded, msg,
                "backward compat failed after presence variants for {:?}",
                msg
            );
        }
    }

    // --- Phase 23: WebRTC Browser P2P tests ---

    #[test]
    fn test_webrtc_message_roundtrip() {
        let messages = vec![
            Message::WebRtcOffer {
                encrypted_sdp: vec![0xDE, 0xAD, 0xBE, 0xEF],
                nonce: [0xAA; 12],
            },
            Message::WebRtcOffer {
                encrypted_sdp: vec![], // empty SDP edge case
                nonce: [0x00; 12],
            },
            Message::WebRtcAnswer {
                encrypted_sdp: vec![0xCA, 0xFE, 0xBA, 0xBE],
                nonce: [0xBB; 12],
            },
            Message::WebRtcIceCandidate {
                encrypted_candidate: vec![0x01, 0x02, 0x03],
                nonce: [0xCC; 12],
            },
            Message::WebRtcIceCandidate {
                encrypted_candidate: vec![], // end-of-candidates signal
                nonce: [0x00; 12],
            },
        ];

        for msg in &messages {
            let bytes = postcard::to_stdvec(msg).unwrap();
            let decoded: Message = postcard::from_bytes(&bytes).unwrap();
            assert_eq!(
                &decoded, msg,
                "WebRTC round-trip failed for {:?}",
                msg
            );
        }
    }

    #[test]
    fn test_discriminant_stability_webrtc() {
        // PeerOffline was discriminant 43. WebRtcOffer must be 44, Answer 45, IceCandidate 46.
        let bytes = postcard::to_stdvec(&Message::WebRtcOffer {
            encrypted_sdp: vec![],
            nonce: [0; 12],
        })
        .unwrap();
        assert_eq!(bytes[0], 44, "WebRtcOffer discriminant must be 44");

        let bytes = postcard::to_stdvec(&Message::WebRtcAnswer {
            encrypted_sdp: vec![],
            nonce: [0; 12],
        })
        .unwrap();
        assert_eq!(bytes[0], 45, "WebRtcAnswer discriminant must be 45");

        let bytes = postcard::to_stdvec(&Message::WebRtcIceCandidate {
            encrypted_candidate: vec![],
            nonce: [0; 12],
        })
        .unwrap();
        assert_eq!(bytes[0], 46, "WebRtcIceCandidate discriminant must be 46");
    }

    #[test]
    fn test_old_variants_stable_after_webrtc() {
        // Verify all pre-Phase-23 variants are unchanged after appending WebRTC variants
        let old_messages = vec![
            Message::Ping,
            Message::Pong,
            Message::ChatEnd,
            Message::DirectFailed,
            Message::FileSelection {
                transfer_id: [0; 16],
                selected_indices: vec![1, 2],
            },
            Message::PeerOffline {
                fingerprint: "abcdef01".into(),
            },
        ];
        for msg in &old_messages {
            let bytes = postcard::to_stdvec(msg).unwrap();
            let decoded: Message = postcard::from_bytes(&bytes).unwrap();
            assert_eq!(
                &decoded, msg,
                "backward compat failed after WebRTC variants for {:?}",
                msg
            );
        }
    }

    // --- Phase 24: Rich Chat tests ---

    /// Round-trip all 9 new rich chat message variants through postcard encode/decode
    #[test]
    fn test_rich_chat_message_roundtrip() {
        let messages = vec![
            Message::ChatReaction {
                target_message_id: [0xAA; 16],
                encrypted_reaction: vec![0xDE, 0xAD],
                nonce: [0xBB; 12],
                is_add: true,
            },
            Message::ChatReaction {
                target_message_id: [0xCC; 16],
                encrypted_reaction: vec![],
                nonce: [0x00; 12],
                is_add: false,
            },
            Message::ChatEdit {
                target_message_id: [0xAA; 16],
                encrypted_content: vec![0xCA, 0xFE],
                nonce: [0xBB; 12],
                edit_version: 1,
            },
            Message::ChatEdit {
                target_message_id: [0xFF; 16],
                encrypted_content: vec![],
                nonce: [0x00; 12],
                edit_version: u32::MAX,
            },
            Message::ChatDelete {
                target_message_id: [0xDD; 16],
            },
            Message::VoiceMessage {
                message_id: [0xAA; 16],
                sequence: 42,
                encrypted_audio: vec![0x01, 0x02, 0x03],
                nonce: [0xBB; 12],
                duration_ms: 0,
                waveform: vec![],
                encrypted_metadata: vec![0xEE; 32],
                metadata_nonce: [0xDD; 12],
            },
            Message::VoiceMessage {
                message_id: [0xFF; 16],
                sequence: 0,
                encrypted_audio: vec![],
                nonce: [0x00; 12],
                duration_ms: 0,
                waveform: vec![],
                encrypted_metadata: vec![],
                metadata_nonce: [0x00; 12],
            },
            Message::MediaAttachment {
                message_id: [0xAA; 16],
                sequence: 7,
                encrypted_data: vec![0xFF; 64],
                nonce: [0xBB; 12],
                mime_type: String::new(),
                width: 0,
                height: 0,
                encrypted_metadata: vec![0xEE; 24],
                metadata_nonce: [0xDD; 12],
            },
            Message::MediaAttachment {
                message_id: [0xBB; 16],
                sequence: 0,
                encrypted_data: vec![],
                nonce: [0x00; 12],
                mime_type: String::new(),
                width: 0,
                height: 0,
                encrypted_metadata: vec![],
                metadata_nonce: [0x00; 12],
            },
            Message::DisappearingTimer {
                duration_secs: 0,
                encrypted_data: vec![0xAB; 20],
                nonce: [0xCC; 12],
            },
            Message::DisappearingTimer {
                duration_secs: 0,
                encrypted_data: vec![],
                nonce: [0x00; 12],
            },
            Message::ChatPoll {
                message_id: [0xAA; 16],
                sequence: 3,
                encrypted_poll: vec![0xDE, 0xAD],
                nonce: [0xBB; 12],
                multi_select: false,
            },
            Message::ChatPoll {
                message_id: [0xBB; 16],
                sequence: 0,
                encrypted_poll: vec![],
                nonce: [0x00; 12],
                multi_select: false,
            },
            Message::ChatPollVote {
                target_message_id: [0xAA; 16],
                encrypted_vote: vec![0x01],
                nonce: [0xCC; 12],
            },
            Message::ChatPollVote {
                target_message_id: [0xBB; 16],
                encrypted_vote: vec![],
                nonce: [0x00; 12],
            },
            Message::LinkPreview {
                target_message_id: [0xAA; 16],
                encrypted_metadata: vec![0xDE, 0xAD, 0xBE, 0xEF],
                nonce: [0xDD; 12],
            },
            Message::LinkPreview {
                target_message_id: [0xBB; 16],
                encrypted_metadata: vec![],
                nonce: [0x00; 12],
            },
        ];

        for msg in &messages {
            let bytes = postcard::to_stdvec(msg).expect("encode should succeed");
            let decoded: Message = postcard::from_bytes(&bytes).expect("decode should succeed");
            assert_eq!(
                &decoded, msg,
                "Rich chat round-trip failed for {:?}",
                msg
            );
        }
    }

    /// Verify discriminant stability for all 9 new rich chat variants (47-55)
    #[test]
    fn test_discriminant_stability_rich_chat() {
        // ChatReaction = 47
        let bytes = postcard::to_stdvec(&Message::ChatReaction {
            target_message_id: [0; 16],
            encrypted_reaction: vec![],
            nonce: [0; 12],
            is_add: true,
        })
        .unwrap();
        assert_eq!(bytes[0], 47, "ChatReaction discriminant must be 47");

        // ChatEdit = 48
        let bytes = postcard::to_stdvec(&Message::ChatEdit {
            target_message_id: [0; 16],
            encrypted_content: vec![],
            nonce: [0; 12],
            edit_version: 0,
        })
        .unwrap();
        assert_eq!(bytes[0], 48, "ChatEdit discriminant must be 48");

        // ChatDelete = 49
        let bytes = postcard::to_stdvec(&Message::ChatDelete {
            target_message_id: [0; 16],
        })
        .unwrap();
        assert_eq!(bytes[0], 49, "ChatDelete discriminant must be 49");

        // VoiceMessage = 50
        let bytes = postcard::to_stdvec(&Message::VoiceMessage {
            message_id: [0; 16],
            sequence: 0,
            encrypted_audio: vec![],
            nonce: [0; 12],
            duration_ms: 0,
            waveform: vec![],
            encrypted_metadata: vec![],
            metadata_nonce: [0; 12],
        })
        .unwrap();
        assert_eq!(bytes[0], 50, "VoiceMessage discriminant must be 50");

        // MediaAttachment = 51
        let bytes = postcard::to_stdvec(&Message::MediaAttachment {
            message_id: [0; 16],
            sequence: 0,
            encrypted_data: vec![],
            nonce: [0; 12],
            mime_type: String::new(),
            width: 0,
            height: 0,
            encrypted_metadata: vec![],
            metadata_nonce: [0; 12],
        })
        .unwrap();
        assert_eq!(bytes[0], 51, "MediaAttachment discriminant must be 51");

        // DisappearingTimer = 52
        let bytes = postcard::to_stdvec(&Message::DisappearingTimer {
            duration_secs: 0,
            encrypted_data: vec![],
            nonce: [0; 12],
        })
        .unwrap();
        assert_eq!(bytes[0], 52, "DisappearingTimer discriminant must be 52");

        // ChatPoll = 53
        let bytes = postcard::to_stdvec(&Message::ChatPoll {
            message_id: [0; 16],
            sequence: 0,
            encrypted_poll: vec![],
            nonce: [0; 12],
            multi_select: false,
        })
        .unwrap();
        assert_eq!(bytes[0], 53, "ChatPoll discriminant must be 53");

        // ChatPollVote = 54
        let bytes = postcard::to_stdvec(&Message::ChatPollVote {
            target_message_id: [0; 16],
            encrypted_vote: vec![],
            nonce: [0; 12],
        })
        .unwrap();
        assert_eq!(bytes[0], 54, "ChatPollVote discriminant must be 54");

        // LinkPreview = 55
        let bytes = postcard::to_stdvec(&Message::LinkPreview {
            target_message_id: [0; 16],
            encrypted_metadata: vec![],
            nonce: [0; 12],
        })
        .unwrap();
        assert_eq!(bytes[0], 55, "LinkPreview discriminant must be 55");
    }

    /// Verify pre-Phase-24 variants still round-trip correctly after appending rich chat variants
    #[test]
    fn test_old_variants_stable_after_rich_chat() {
        let old_messages = vec![
            Message::Ping,
            Message::Pong,
            Message::ChatEnd,
            Message::DirectFailed,
            Message::FileSelection {
                transfer_id: [0; 16],
                selected_indices: vec![1, 2],
            },
            Message::PeerOffline {
                fingerprint: "abcdef01".into(),
            },
            Message::WebRtcIceCandidate {
                encrypted_candidate: vec![0x01, 0x02],
                nonce: [0xAA; 12],
            },
            Message::ChatText {
                message_id: [0xAA; 16],
                sequence: 1,
                ciphertext: vec![0xDE, 0xAD],
                nonce: [0xBB; 12],
            },
            Message::HandshakeInit {
                protocol_version: 2,
                kem_capabilities: vec![0, 1],
                cpace_public: [0xCC; 32],
                nonce: [0xDD; 16],
            },
        ];
        for msg in &old_messages {
            let bytes = postcard::to_stdvec(msg).unwrap();
            let decoded: Message = postcard::from_bytes(&bytes).unwrap();
            assert_eq!(
                &decoded, msg,
                "backward compat failed after rich chat variants for {:?}",
                msg
            );
        }
    }

    #[test]
    fn pool_acquire_request_roundtrip() {
        let msg = Message::PoolAcquireRequest {
            requester_node: "node-1".to_string(),
            session_id_prefix: "prefix-".to_string(),
        };
        let bytes = postcard::to_stdvec(&msg).unwrap();
        let decoded: Message = postcard::from_bytes(&bytes).unwrap();
        match decoded {
            Message::PoolAcquireRequest { requester_node, session_id_prefix } => {
                assert_eq!(requester_node, "node-1");
                assert_eq!(session_id_prefix, "prefix-");
            }
            _ => panic!("wrong variant"),
        }
    }

    #[test]
    fn pool_health_report_roundtrip() {
        let msg = Message::PoolHealthReport {
            node_id: "node-2".to_string(),
            active_browsers: 3,
            idle_browsers: 1,
            max_browsers: 4,
            timestamp: 1234567890,
        };
        let bytes = postcard::to_stdvec(&msg).unwrap();
        let decoded: Message = postcard::from_bytes(&bytes).unwrap();
        match decoded {
            Message::PoolHealthReport { node_id, active_browsers, .. } => {
                assert_eq!(node_id, "node-2");
                assert_eq!(active_browsers, 3);
            }
            _ => panic!("wrong variant"),
        }
    }
}
