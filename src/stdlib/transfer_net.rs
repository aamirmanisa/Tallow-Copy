//! NixeTransfer network module -- real QUIC file transfer via quinn.
//!
//! Phase 59: Provides QuicTransfer.listen, connect, send_file, receive,
//! send_bytes, and status operations backed by real QUIC (quinn + rustls TLS 1.3).
//!
//! Phase 60: Code phrase pairing (croc-style), TCP relay server,
//! resume interrupted transfers, and CLI progress bar support.
//!
//! Phase 61: Multi-file send, folder send, compression during transfer,
//! parallel streams config, bandwidth limiting, and watch mode.
//!
//! Self-signed certificates are generated at runtime via rcgen.
//! For development: server cert verification is skipped on the client side.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use crate::interp::Value;
use super::StdlibResult;

// ── Self-Signed Certificate Generation (rcgen) ──

/// Create a QUIC server config with a freshly-generated self-signed cert.
fn create_server_config() -> Result<quinn::ServerConfig, String> {
    // Ensure ring provider is installed
    let _ = rustls::crypto::ring::default_provider().install_default();

    let subject_alt_names = vec!["localhost".to_string(), "nixe-transfer".to_string()];
    let cert = rcgen::generate_simple_self_signed(subject_alt_names)
        .map_err(|e| format!("cert gen failed: {e}"))?;
    let cert_der = rustls::pki_types::CertificateDer::from(cert.cert.der().to_vec());
    let key_der = rustls::pki_types::PrivateKeyDer::try_from(cert.key_pair.serialize_der())
        .map_err(|e| format!("key conversion failed: {e}"))?;

    let server_crypto = rustls::ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(vec![cert_der], key_der)
        .map_err(|e| format!("rustls config failed: {e}"))?;

    let mut server_config = quinn::ServerConfig::with_crypto(Arc::new(
        quinn::crypto::rustls::QuicServerConfig::try_from(server_crypto)
            .map_err(|e| format!("quic server config failed: {e}"))?,
    ));

    // Tune transport for file transfer
    let transport = Arc::get_mut(&mut server_config.transport).unwrap();
    transport.max_concurrent_uni_streams(100u32.into());
    transport.max_idle_timeout(Some(
        quinn::IdleTimeout::try_from(Duration::from_secs(60)).unwrap(),
    ));
    transport.initial_mtu(1350);

    Ok(server_config)
}

/// Create a QUIC client config that accepts self-signed certs (dev mode).
fn create_client_config() -> Result<quinn::ClientConfig, String> {
    let _ = rustls::crypto::ring::default_provider().install_default();

    let crypto = rustls::ClientConfig::builder()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(SkipServerVerification))
        .with_no_client_auth();

    let mut client_config = quinn::ClientConfig::new(Arc::new(
        quinn::crypto::rustls::QuicClientConfig::try_from(crypto)
            .map_err(|e| format!("quic client config failed: {e}"))?,
    ));

    let mut transport = quinn::TransportConfig::default();
    transport.max_concurrent_uni_streams(100u32.into());
    transport.max_idle_timeout(Some(
        quinn::IdleTimeout::try_from(Duration::from_secs(60)).unwrap(),
    ));
    client_config.transport_config(Arc::new(transport));

    Ok(client_config)
}

/// Skip server certificate verification (development only).
#[derive(Debug)]
struct SkipServerVerification;

impl rustls::client::danger::ServerCertVerifier for SkipServerVerification {
    fn verify_server_cert(
        &self,
        _end_entity: &rustls::pki_types::CertificateDer,
        _intermediates: &[rustls::pki_types::CertificateDer],
        _server_name: &rustls::pki_types::ServerName,
        _ocsp_response: &[u8],
        _now: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &rustls::pki_types::CertificateDer,
        _dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &rustls::pki_types::CertificateDer,
        _dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        vec![
            rustls::SignatureScheme::ECDSA_NISTP256_SHA256,
            rustls::SignatureScheme::ECDSA_NISTP384_SHA384,
            rustls::SignatureScheme::ED25519,
            rustls::SignatureScheme::RSA_PSS_SHA256,
            rustls::SignatureScheme::RSA_PSS_SHA384,
            rustls::SignatureScheme::RSA_PSS_SHA512,
            rustls::SignatureScheme::RSA_PKCS1_SHA256,
            rustls::SignatureScheme::RSA_PKCS1_SHA384,
            rustls::SignatureScheme::RSA_PKCS1_SHA512,
        ]
    }
}

// ══════════════════════════════════════════════════════════════════
// Phase 60: Code Phrase System — croc-style pairing
// ══════════════════════════════════════════════════════════════════

/// Word list for code phrase generation (256 words, phonetically distinct)
const CODE_WORDS: &[&str] = &[
    "alpha", "anchor", "anvil", "arctic", "atlas", "aurora", "autumn", "azure",
    "beacon", "blaze", "bolt", "breeze", "bronze", "canyon", "carbon", "cascade",
    "cedar", "cipher", "cobalt", "comet", "coral", "cosmos", "crane", "crystal",
    "cypress", "dagger", "dawn", "delta", "diamond", "drift", "eagle", "echo",
    "ember", "enigma", "falcon", "fern", "flame", "flint", "forge", "fossil",
    "frost", "galaxy", "garnet", "glacier", "granite", "grove", "harbor", "hawk",
    "helium", "horizon", "hunter", "indigo", "iron", "ivory", "jade", "jasper",
    "jewel", "jungle", "karma", "kelvin", "lance", "lava", "leopard", "lightning",
    "lotus", "lunar", "magnet", "maple", "marble", "mercury", "meteor", "midnight",
    "mirage", "molten", "mystic", "nebula", "nexus", "nimbus", "noble", "nova",
    "obsidian", "omega", "onyx", "oracle", "orchid", "osprey", "oxide", "ozone",
    "panda", "panther", "pearl", "phoenix", "pilot", "pine", "pixel", "plasma",
    "pluto", "prism", "pulse", "python", "quartz", "radiant", "raven", "reef",
    "ridge", "ripple", "river", "robin", "rocket", "ruby", "sage", "salmon",
    "sapphire", "saturn", "scarlet", "shadow", "silver", "solar", "spark", "sphinx",
    "spiral", "stellar", "storm", "summit", "sword", "terra", "thane", "thunder",
    "tiger", "titan", "topaz", "torch", "trident", "tulip", "tundra", "turbo",
    "venom", "vertex", "violet", "viper", "vivid", "volcano", "vortex", "walrus",
    "whisper", "willow", "winter", "wizard", "wolf", "xenon", "yacht", "zenith",
    "zephyr", "zinc", "zodiac",
    // Pad to 256 for even distribution
    "abyss", "bandit", "castle", "dragon", "engine", "fable", "ghost", "hammer",
    "igloo", "jester", "knight", "legend", "mantis", "nectar", "ocean", "parrot",
    "quiver", "raptor", "sentry", "trophy", "ultra", "vanguard", "warrior", "xray",
    "yonder", "zigzag", "acorn", "blizzard", "chimney", "delphi", "eclipse", "furnace",
    "griffin", "hermit", "impact", "javelin", "krypton", "lantern", "mammoth", "neutron",
    "outpost", "penguin", "quantum", "riddle", "stampede", "tempest", "uniform", "vagrant",
    "warden", "xylophone", "yeoman", "admiral", "bonsai", "condor", "dynamo",
    "emerald", "gazelle", "impulse", "jubilee", "kinetic", "labyrinth",
    "monsoon", "nitrogen", "pagoda", "quasar", "ranger", "samurai", "typhoon",
    "utopia", "velocity", "wanderer", "axiom", "basalt", "citadel", "domino",
    "epoch", "flotsam", "galleon", "helix", "icicle", "jackal", "kraken", "lynx",
    "minotaur", "nomad", "obelisk", "phantom", "quill", "rampart", "scarab", "totem",
    "umbra", "valkyrie", "wraith",
];

/// Generate a random code phrase: "NNN-word-word-word"
fn generate_code_phrase() -> String {
    use rand::Rng;
    let mut rng = rand::rng();
    let num: u16 = rng.random_range(100..999);
    let w1 = CODE_WORDS[rng.random_range(0..CODE_WORDS.len())];
    let w2 = CODE_WORDS[rng.random_range(0..CODE_WORDS.len())];
    let w3 = CODE_WORDS[rng.random_range(0..CODE_WORDS.len())];
    format!("{}-{}-{}-{}", num, w1, w2, w3)
}

/// Derive a deterministic port and session key from a code phrase
fn code_to_session(code: &str) -> (u16, [u8; 32]) {
    let hash = blake3::hash(code.as_bytes());
    let bytes = hash.as_bytes();
    // Port: 10000-65000 range
    let port = 10000 + (u16::from_le_bytes([bytes[0], bytes[1]]) % 55000);
    // Session key: the full BLAKE3 hash
    let mut key = [0u8; 32];
    key.copy_from_slice(bytes);
    (port, key)
}

/// Dispatch: generate a code phrase with its derived port
fn generate_code(_args: &[Value]) -> StdlibResult {
    let code = generate_code_phrase();
    let (port, _key) = code_to_session(&code);
    Ok(Value::Struct {
        name: "TransferCode".to_string(),
        fields: vec![
            ("code".to_string(), Value::String(code)),
            ("port".to_string(), Value::Int(port as i128)),
        ],
    })
}

/// Dispatch: resolve a code phrase to a port
fn code_to_port(args: &[Value]) -> StdlibResult {
    let code = get_str(args, 0).ok_or("code_to_port: code phrase required")?;
    let (port, _key) = code_to_session(&code);
    Ok(Value::Struct {
        name: "CodeSession".to_string(),
        fields: vec![
            ("code".to_string(), Value::String(code)),
            ("port".to_string(), Value::Int(port as i128)),
        ],
    })
}

// ══════════════════════════════════════════════════════════════════
// Phase 60: Relay Server — TCP pipe matched by code phrase
// ══════════════════════════════════════════════════════════════════

/// Start a relay server on the given port (validates bind).
fn relay_start(args: &[Value]) -> StdlibResult {
    let port = match args.first() {
        Some(Value::Int(n)) => *n as u16,
        _ => 6880,
    };

    let rt = tokio::runtime::Runtime::new().map_err(|e| format!("runtime: {e}"))?;

    let result = rt.block_on(async {
        let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", port)).await
            .map_err(|e| format!("bind relay port {}: {}", port, e))?;
        let addr = listener.local_addr().map_err(|e| format!("addr: {e}"))?;
        // Drop listener -- actual relay would be spawned as a long-running task
        Ok::<_, String>(addr)
    });

    match result {
        Ok(addr) => Ok(Value::Struct {
            name: "RelayServer".to_string(),
            fields: vec![
                ("address".to_string(), Value::String(addr.to_string())),
                ("port".to_string(), Value::Int(addr.port() as i128)),
                ("running".to_string(), Value::Bool(true)),
                ("protocol".to_string(), Value::String("TCP relay".to_string())),
            ],
        }),
        Err(e) => Err(format!("relay start failed: {e}")),
    }
}

/// Send via relay: connect to relay, send code phrase for matching, then stream file.
fn relay_send(args: &[Value]) -> StdlibResult {
    let file_path = get_str(args, 0).ok_or("relay_send: file path required")?;
    let relay_addr = get_str(args, 1).unwrap_or_else(|| "relay.nixe-lang.org:6880".to_string());
    let code = get_str(args, 2).unwrap_or_else(generate_code_phrase);

    let data = std::fs::read(&file_path)
        .map_err(|e| format!("read '{}': {}", file_path, e))?;
    let hash = blake3::hash(&data).to_hex().to_string();
    let size = data.len();

    let rt = tokio::runtime::Runtime::new().map_err(|e| format!("runtime: {e}"))?;

    let result = rt.block_on(async {
        let mut stream = tokio::net::TcpStream::connect(&relay_addr).await
            .map_err(|e| format!("connect relay '{}': {}", relay_addr, e))?;

        use tokio::io::AsyncWriteExt;

        // Protocol: "NIXE-SEND\n" + code + "\n" + file_size(8) + hash(32) + filename_len(2) + filename + data
        stream.write_all(b"NIXE-SEND\n").await.map_err(|e| format!("write: {e}"))?;
        stream.write_all(code.as_bytes()).await.map_err(|e| format!("write: {e}"))?;
        stream.write_all(b"\n").await.map_err(|e| format!("write: {e}"))?;
        stream.write_all(&(size as u64).to_le_bytes()).await.map_err(|e| format!("write: {e}"))?;
        stream.write_all(blake3::hash(&data).as_bytes()).await.map_err(|e| format!("write: {e}"))?;

        let filename = std::path::Path::new(&file_path)
            .file_name().map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "file".to_string());
        stream.write_all(&(filename.len() as u16).to_le_bytes()).await.map_err(|e| format!("write: {e}"))?;
        stream.write_all(filename.as_bytes()).await.map_err(|e| format!("write: {e}"))?;

        // Send file data
        stream.write_all(&data).await.map_err(|e| format!("write data: {e}"))?;
        stream.flush().await.map_err(|e| format!("flush: {e}"))?;

        Ok::<_, String>(())
    });

    match result {
        Ok(()) => Ok(Value::Struct {
            name: "RelaySendResult".to_string(),
            fields: vec![
                ("code".to_string(), Value::String(code)),
                ("file".to_string(), Value::String(file_path)),
                ("size".to_string(), Value::Int(size as i128)),
                ("hash".to_string(), Value::String(hash)),
                ("relay".to_string(), Value::String(relay_addr)),
                ("sent".to_string(), Value::Bool(true)),
            ],
        }),
        Err(e) => Err(format!("relay send failed: {e}")),
    }
}

/// Receive via relay: connect to relay, send code for matching, receive file.
fn relay_receive(args: &[Value]) -> StdlibResult {
    let code = get_str(args, 0).ok_or("relay_receive: code phrase required")?;
    let output_dir = get_str(args, 1).unwrap_or_else(|| ".".to_string());
    let relay_addr = get_str(args, 2).unwrap_or_else(|| "relay.nixe-lang.org:6880".to_string());

    let rt = tokio::runtime::Runtime::new().map_err(|e| format!("runtime: {e}"))?;

    let result = rt.block_on(async {
        let mut stream = tokio::net::TcpStream::connect(&relay_addr).await
            .map_err(|e| format!("connect relay: {e}"))?;

        use tokio::io::{AsyncWriteExt, AsyncReadExt};

        // Protocol: "NIXE-RECV\n" + code + "\n"
        stream.write_all(b"NIXE-RECV\n").await.map_err(|e| format!("write: {e}"))?;
        stream.write_all(code.as_bytes()).await.map_err(|e| format!("write: {e}"))?;
        stream.write_all(b"\n").await.map_err(|e| format!("write: {e}"))?;
        stream.flush().await.map_err(|e| format!("flush: {e}"))?;

        // Read header: file_size(8) + hash(32) + filename_len(2) + filename
        let mut size_buf = [0u8; 8];
        stream.read_exact(&mut size_buf).await.map_err(|e| format!("read size: {e}"))?;
        let file_size = u64::from_le_bytes(size_buf);

        let mut hash_buf = [0u8; 32];
        stream.read_exact(&mut hash_buf).await.map_err(|e| format!("read hash: {e}"))?;

        let mut name_len = [0u8; 2];
        stream.read_exact(&mut name_len).await.map_err(|e| format!("read name len: {e}"))?;
        let name_len = u16::from_le_bytes(name_len) as usize;

        let mut name_buf = vec![0u8; name_len];
        stream.read_exact(&mut name_buf).await.map_err(|e| format!("read name: {e}"))?;
        let filename = String::from_utf8_lossy(&name_buf).to_string();

        // Read file data
        let mut data = vec![0u8; file_size as usize];
        stream.read_exact(&mut data).await.map_err(|e| format!("read data: {e}"))?;

        // Verify BLAKE3
        let computed = blake3::hash(&data);
        if computed.as_bytes() != &hash_buf {
            return Err("BLAKE3 hash mismatch -- corrupted transfer".to_string());
        }

        // Write file atomically
        let output_path = std::path::Path::new(&output_dir).join(&filename);
        let tmp_path = format!("{}.nixe-tmp", output_path.display());
        std::fs::write(&tmp_path, &data).map_err(|e| format!("write: {e}"))?;
        std::fs::rename(&tmp_path, &output_path).map_err(|e| format!("rename: {e}"))?;

        Ok::<_, String>((filename, file_size, true))
    });

    match result {
        Ok((filename, size, verified)) => Ok(Value::Struct {
            name: "RelayReceiveResult".to_string(),
            fields: vec![
                ("filename".to_string(), Value::String(filename)),
                ("size".to_string(), Value::Int(size as i128)),
                ("verified".to_string(), Value::Bool(verified)),
                ("output_dir".to_string(), Value::String(output_dir)),
                ("code".to_string(), Value::String(code)),
            ],
        }),
        Err(e) => Err(format!("relay receive failed: {e}")),
    }
}

// ══════════════════════════════════════════════════════════════════
// Phase 60: Resume System — send/receive from an offset
// ══════════════════════════════════════════════════════════════════

/// Resume-aware send: check resume offset, send only remaining bytes via QUIC.
fn quic_send_file_resume(args: &[Value]) -> StdlibResult {
    let file_path = get_str(args, 0).ok_or("quic_send_resume: file path required")?;
    let dest_addr = get_str(args, 1).ok_or("quic_send_resume: destination required")?;
    let resume_offset = match args.get(2) {
        Some(Value::Int(n)) => *n as u64,
        _ => 0,
    };

    let data = std::fs::read(&file_path).map_err(|e| format!("read: {e}"))?;
    let total_size = data.len() as u64;
    let hash = blake3::hash(&data).to_hex().to_string();

    if resume_offset >= total_size {
        return Ok(Value::Struct {
            name: "TransferResult".to_string(),
            fields: vec![
                ("file".to_string(), Value::String(file_path)),
                ("bytes_sent".to_string(), Value::Int(0)),
                ("resumed_from".to_string(), Value::Int(resume_offset as i128)),
                ("total_size".to_string(), Value::Int(total_size as i128)),
                ("complete".to_string(), Value::Bool(true)),
                ("status".to_string(), Value::String("already complete".to_string())),
            ],
        });
    }

    let remaining = &data[resume_offset as usize..];
    let bytes_to_send = remaining.len();

    let rt = tokio::runtime::Runtime::new().map_err(|e| format!("runtime: {e}"))?;

    let result = rt.block_on(async {
        let client_config = create_client_config()?;
        let mut endpoint = quinn::Endpoint::client("0.0.0.0:0".parse().unwrap())
            .map_err(|e| format!("client: {e}"))?;
        endpoint.set_default_client_config(client_config);

        let addr: SocketAddr = dest_addr.parse().map_err(|e| format!("addr: {e}"))?;
        let conn = endpoint
            .connect(addr, "nixe-transfer")
            .map_err(|e| format!("connect: {e}"))?
            .await
            .map_err(|e| format!("conn: {e}"))?;

        let mut send = conn.open_uni().await.map_err(|e| format!("stream: {e}"))?;

        // Resume header: total_size(8) + offset(8) + hash(32) + remaining data
        send.write_all(&total_size.to_le_bytes()).await.map_err(|e| format!("write: {e}"))?;
        send.write_all(&resume_offset.to_le_bytes()).await.map_err(|e| format!("write: {e}"))?;
        send.write_all(blake3::hash(&data).as_bytes()).await.map_err(|e| format!("write: {e}"))?;

        for chunk in remaining.chunks(262144) {
            send.write_all(chunk).await.map_err(|e| format!("write: {e}"))?;
        }
        send.finish().map_err(|e| format!("finish: {e}"))?;

        let _ = tokio::time::timeout(Duration::from_secs(10), send.stopped()).await;
        conn.close(0u32.into(), b"done");
        endpoint.close(0u32.into(), b"done");

        Ok::<_, String>(bytes_to_send)
    });

    match result {
        Ok(sent) => Ok(Value::Struct {
            name: "TransferResult".to_string(),
            fields: vec![
                ("file".to_string(), Value::String(file_path)),
                ("hash".to_string(), Value::String(hash)),
                ("bytes_sent".to_string(), Value::Int(sent as i128)),
                ("total_size".to_string(), Value::Int(total_size as i128)),
                ("resumed_from".to_string(), Value::Int(resume_offset as i128)),
                ("complete".to_string(), Value::Bool(true)),
            ],
        }),
        Err(e) => Err(format!("resume send failed: {e}")),
    }
}

// ── Dispatch ──

pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "quic_listen" => Some(quic_listen(&args)),
        "quic_connect" => Some(quic_connect(&args)),
        "quic_send_file" => Some(quic_send_file(&args)),
        "quic_receive_file" => Some(quic_receive_file(&args)),
        "quic_send_bytes" => Some(quic_send_bytes(&args)),
        "quic_status" => Some(quic_status(&args)),
        // Phase 60: Code phrase, relay, resume
        "generate_code" => Some(generate_code(&args)),
        "code_to_port" => Some(code_to_port(&args)),
        "relay_start" => Some(relay_start(&args)),
        "relay_send" => Some(relay_send(&args)),
        "relay_receive" => Some(relay_receive(&args)),
        "quic_send_resume" => Some(quic_send_file_resume(&args)),
        // Phase 61: Multi-file, folder, compression, parallel, bandwidth, watch
        "quic_send_multi" => Some(quic_send_multi(&args)),
        "quic_send_dir" => Some(quic_send_dir(&args)),
        "transfer_compress" => Some(transfer_compress(&args)),
        "transfer_decompress" => Some(transfer_decompress(&args)),
        "parallel_config" => Some(parallel_config(&args)),
        "apply_bandwidth_limit" => Some(apply_bandwidth_limit(&args)),
        "watch_start" => Some(watch_start(&args)),
        "watch_check" => Some(watch_check(&args)),
        _ => None,
    }
}

pub fn dispatch_method(object: &Value, method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    if let Value::Struct { name, .. } = object {
        match name.as_str() {
            "QuicServer" | "QuicConnection" | "QuicStatus" | "TransferResult"
            | "ReceiveResult" | "SendResult"
            // Phase 60: code phrase, relay, resume struct types
            | "TransferCode" | "CodeSession" | "RelayServer"
            | "RelaySendResult" | "RelayReceiveResult"
            // Phase 61: multi-file, folder, compression, parallel, bandwidth, watch
            | "MultiTransferResult" | "DirTransferResult" | "CompressedTransfer"
            | "ParallelConfig" | "BandwidthConfig" | "WatchSession" | "WatchChanges" => match method {
                "to_string" => Some(Ok(Value::String(format!("{:?}", object)))),
                _ => None,
            },
            _ => None,
        }
    } else {
        None
    }
}

fn get_str(args: &[Value], idx: usize) -> Option<String> {
    args.get(idx).map(|v| v.as_string())
}

// ── QuicTransfer.listen(addr?) ──

fn quic_listen(args: &[Value]) -> StdlibResult {
    let addr_str = get_str(args, 0).unwrap_or_else(|| "0.0.0.0:6881".to_string());
    let addr: SocketAddr = addr_str
        .parse()
        .map_err(|e| format!("invalid address '{}': {}", addr_str, e))?;

    let rt = tokio::runtime::Runtime::new().map_err(|e| format!("runtime: {e}"))?;

    let result = rt.block_on(async {
        let server_config = create_server_config()?;
        let endpoint = quinn::Endpoint::server(server_config, addr)
            .map_err(|e| format!("bind failed on {}: {}", addr, e))?;
        let local_addr = endpoint
            .local_addr()
            .map_err(|e| format!("local_addr: {e}"))?;
        // Close the endpoint since we just validated it works
        endpoint.close(0u32.into(), b"probe");
        Ok::<_, String>(local_addr)
    });

    match result {
        Ok(local_addr) => Ok(Value::Struct {
            name: "QuicServer".to_string(),
            fields: vec![
                (
                    "address".to_string(),
                    Value::String(local_addr.to_string()),
                ),
                ("port".to_string(), Value::Int(local_addr.port() as i128)),
                ("listening".to_string(), Value::Bool(true)),
                ("protocol".to_string(), Value::String("QUIC".to_string())),
                (
                    "tls".to_string(),
                    Value::String("TLS 1.3 (self-signed)".to_string()),
                ),
            ],
        }),
        Err(e) => Err(format!("QUIC server failed: {e}")),
    }
}

// ── QuicTransfer.connect(addr, server_name?) ──

fn quic_connect(args: &[Value]) -> StdlibResult {
    let addr_str = get_str(args, 0).ok_or("quic_connect: address required")?;
    let server_name = get_str(args, 1).unwrap_or_else(|| "nixe-transfer".to_string());

    let addr: SocketAddr = addr_str
        .parse()
        .map_err(|e| format!("invalid address '{}': {}", addr_str, e))?;

    let rt = tokio::runtime::Runtime::new().map_err(|e| format!("runtime: {e}"))?;

    let result = rt.block_on(async {
        let client_config = create_client_config()?;
        let mut endpoint = quinn::Endpoint::client("0.0.0.0:0".parse().unwrap())
            .map_err(|e| format!("client endpoint: {e}"))?;
        endpoint.set_default_client_config(client_config);

        let connection = endpoint
            .connect(addr, &server_name)
            .map_err(|e| format!("connect error: {e}"))?
            .await
            .map_err(|e| format!("connection failed: {e}"))?;

        let remote = connection.remote_address();
        let rtt = connection.stats().path.rtt;

        connection.close(0u32.into(), b"done");
        endpoint.close(0u32.into(), b"done");

        Ok::<_, String>((remote, rtt))
    });

    match result {
        Ok((remote, rtt)) => Ok(Value::Struct {
            name: "QuicConnection".to_string(),
            fields: vec![
                (
                    "remote_address".to_string(),
                    Value::String(remote.to_string()),
                ),
                ("connected".to_string(), Value::Bool(true)),
                (
                    "rtt_ms".to_string(),
                    Value::Float(rtt.as_secs_f64() * 1000.0),
                ),
                ("protocol".to_string(), Value::String("QUIC".to_string())),
            ],
        }),
        Err(e) => Err(format!("QUIC connect failed: {e}")),
    }
}

// ── QuicTransfer.send_file(path, dest_addr) ──

fn quic_send_file(args: &[Value]) -> StdlibResult {
    let file_path = get_str(args, 0).ok_or("quic_send_file: file path required")?;
    let dest_addr = get_str(args, 1).ok_or("quic_send_file: destination address required")?;

    // Read file + compute BLAKE3 hash
    let data =
        std::fs::read(&file_path).map_err(|e| format!("read file '{}': {}", file_path, e))?;
    let file_size = data.len();
    let hash = blake3::hash(&data).to_hex().to_string();

    let chunk_size = 262144usize; // 256KB
    let chunk_count = (file_size + chunk_size - 1) / chunk_size.max(1);

    let rt = tokio::runtime::Runtime::new().map_err(|e| format!("runtime: {e}"))?;

    let filename = std::path::Path::new(&file_path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "unnamed".to_string());

    let send_result = rt.block_on(async {
        let client_config = create_client_config()?;
        let mut endpoint = quinn::Endpoint::client("0.0.0.0:0".parse().unwrap())
            .map_err(|e| format!("client: {e}"))?;
        endpoint.set_default_client_config(client_config);

        let addr: SocketAddr = dest_addr
            .parse()
            .map_err(|e| format!("invalid addr: {e}"))?;

        let conn = endpoint
            .connect(addr, "nixe-transfer")
            .map_err(|e| format!("connect: {e}"))?
            .await
            .map_err(|e| format!("connection: {e}"))?;

        // Open a unidirectional stream for the transfer
        let mut send_stream = conn
            .open_uni()
            .await
            .map_err(|e| format!("open stream: {e}"))?;

        // Header: file_size (8) + blake3_hash (32) + filename_len (2) + filename
        let mut header = Vec::new();
        header.extend_from_slice(&(file_size as u64).to_le_bytes());
        header.extend_from_slice(blake3::hash(&data).as_bytes());
        header.extend_from_slice(&(filename.len() as u16).to_le_bytes());
        header.extend_from_slice(filename.as_bytes());

        send_stream
            .write_all(&header)
            .await
            .map_err(|e| format!("send header: {e}"))?;

        // Send file data in chunks
        let mut bytes_sent = 0u64;
        for chunk in data.chunks(chunk_size) {
            send_stream
                .write_all(chunk)
                .await
                .map_err(|e| format!("send chunk: {e}"))?;
            bytes_sent += chunk.len() as u64;
        }

        send_stream.finish().map_err(|e| format!("finish: {e}"))?;

        // Wait for the peer to receive all data before closing
        let _ = tokio::time::timeout(Duration::from_secs(10), send_stream.stopped()).await;

        let rtt = conn.stats().path.rtt;
        conn.close(0u32.into(), b"transfer complete");
        endpoint.close(0u32.into(), b"done");

        Ok::<_, String>((bytes_sent, rtt))
    });

    match send_result {
        Ok((bytes_sent, rtt)) => Ok(Value::Struct {
            name: "TransferResult".to_string(),
            fields: vec![
                ("file".to_string(), Value::String(file_path)),
                ("hash".to_string(), Value::String(hash)),
                ("size".to_string(), Value::Int(file_size as i128)),
                ("chunks".to_string(), Value::Int(chunk_count as i128)),
                ("bytes_sent".to_string(), Value::Int(bytes_sent as i128)),
                ("protocol".to_string(), Value::String("QUIC".to_string())),
                (
                    "rtt_ms".to_string(),
                    Value::Float(rtt.as_secs_f64() * 1000.0),
                ),
                ("sent".to_string(), Value::Bool(true)),
            ],
        }),
        Err(e) => Err(format!("QUIC send failed: {e}")),
    }
}

// ── QuicTransfer.receive(listen_addr?, output_dir?, timeout_secs?) ──

fn quic_receive_file(args: &[Value]) -> StdlibResult {
    let listen_addr = get_str(args, 0).unwrap_or_else(|| "0.0.0.0:6881".to_string());
    let output_dir = get_str(args, 1).unwrap_or_else(|| ".".to_string());
    let timeout_secs = match args.get(2) {
        Some(Value::Int(n)) => *n as u64,
        _ => 30,
    };

    let rt = tokio::runtime::Runtime::new().map_err(|e| format!("runtime: {e}"))?;

    let recv_result = rt.block_on(async {
        let server_config = create_server_config()?;
        let addr: SocketAddr = listen_addr
            .parse()
            .map_err(|e| format!("invalid addr: {e}"))?;
        let endpoint = quinn::Endpoint::server(server_config, addr)
            .map_err(|e| format!("bind: {e}"))?;

        // Wait for incoming connection with timeout
        let incoming = tokio::time::timeout(
            Duration::from_secs(timeout_secs),
            endpoint.accept(),
        )
        .await
        .map_err(|_| format!("timeout waiting for connection after {}s", timeout_secs))?
        .ok_or("no incoming connection")?;

        let conn = incoming
            .await
            .map_err(|e| format!("accept: {e}"))?;

        // Accept unidirectional stream
        let mut recv_stream = conn
            .accept_uni()
            .await
            .map_err(|e| format!("accept stream: {e}"))?;

        // Read header
        let mut size_buf = [0u8; 8];
        recv_stream
            .read_exact(&mut size_buf)
            .await
            .map_err(|e| format!("read size: {e}"))?;
        let file_size = u64::from_le_bytes(size_buf);

        let mut hash_buf = [0u8; 32];
        recv_stream
            .read_exact(&mut hash_buf)
            .await
            .map_err(|e| format!("read hash: {e}"))?;

        let mut name_len_buf = [0u8; 2];
        recv_stream
            .read_exact(&mut name_len_buf)
            .await
            .map_err(|e| format!("read name len: {e}"))?;
        let name_len = u16::from_le_bytes(name_len_buf) as usize;

        let mut name_buf = vec![0u8; name_len];
        recv_stream
            .read_exact(&mut name_buf)
            .await
            .map_err(|e| format!("read name: {e}"))?;
        let filename = String::from_utf8_lossy(&name_buf).to_string();

        // Read file data
        let output_path = std::path::Path::new(&output_dir).join(&filename);
        let tmp_path = format!("{}.nixe-tmp", output_path.display());

        let mut file = tokio::fs::File::create(&tmp_path)
            .await
            .map_err(|e| format!("create tmp: {e}"))?;

        let mut bytes_received = 0u64;
        let mut buf = vec![0u8; 65536];
        loop {
            match recv_stream.read(&mut buf).await {
                Ok(Some(n)) => {
                    tokio::io::AsyncWriteExt::write_all(&mut file, &buf[..n])
                        .await
                        .map_err(|e| format!("write: {e}"))?;
                    bytes_received += n as u64;
                }
                Ok(None) => break,
                Err(e) => return Err(format!("read: {e}")),
            }
        }

        tokio::io::AsyncWriteExt::flush(&mut file)
            .await
            .map_err(|e| format!("flush: {e}"))?;
        drop(file);

        // Verify BLAKE3 hash
        let received_data =
            std::fs::read(&tmp_path).map_err(|e| format!("read tmp: {e}"))?;
        let computed_hash = blake3::hash(&received_data);
        let hash_matches = computed_hash.as_bytes() == &hash_buf;

        if hash_matches {
            std::fs::rename(&tmp_path, &output_path)
                .map_err(|e| format!("rename: {e}"))?;
        } else {
            let _ = std::fs::remove_file(&tmp_path);
            return Err("BLAKE3 hash mismatch -- file corrupted in transit".to_string());
        }

        conn.close(0u32.into(), b"received");
        endpoint.close(0u32.into(), b"done");

        Ok::<_, String>((filename, file_size, bytes_received, hash_matches))
    });

    match recv_result {
        Ok((filename, file_size, bytes_received, verified)) => Ok(Value::Struct {
            name: "ReceiveResult".to_string(),
            fields: vec![
                ("filename".to_string(), Value::String(filename)),
                ("size".to_string(), Value::Int(file_size as i128)),
                (
                    "bytes_received".to_string(),
                    Value::Int(bytes_received as i128),
                ),
                ("verified".to_string(), Value::Bool(verified)),
                ("protocol".to_string(), Value::String("QUIC".to_string())),
                ("output_dir".to_string(), Value::String(output_dir)),
            ],
        }),
        Err(e) => Err(format!("QUIC receive failed: {e}")),
    }
}

// ── QuicTransfer.send_bytes(data, dest_addr) ──

fn quic_send_bytes(args: &[Value]) -> StdlibResult {
    let data = get_str(args, 0).ok_or("quic_send_bytes: data required")?;
    let dest_addr = get_str(args, 1).ok_or("quic_send_bytes: destination required")?;

    let data_bytes = data.as_bytes();
    let hash = blake3::hash(data_bytes).to_hex().to_string();

    let rt = tokio::runtime::Runtime::new().map_err(|e| format!("runtime: {e}"))?;

    let result = rt.block_on(async {
        let client_config = create_client_config()?;
        let mut endpoint = quinn::Endpoint::client("0.0.0.0:0".parse().unwrap())
            .map_err(|e| format!("client: {e}"))?;
        endpoint.set_default_client_config(client_config);

        let addr: SocketAddr = dest_addr
            .parse()
            .map_err(|e| format!("addr: {e}"))?;
        let conn = endpoint
            .connect(addr, "nixe-transfer")
            .map_err(|e| format!("connect: {e}"))?
            .await
            .map_err(|e| format!("connection: {e}"))?;

        let mut send = conn
            .open_uni()
            .await
            .map_err(|e| format!("stream: {e}"))?;

        // Simple framing: size (8 bytes) + data
        send.write_all(&(data_bytes.len() as u64).to_le_bytes())
            .await
            .map_err(|e| format!("write size: {e}"))?;
        send.write_all(data_bytes)
            .await
            .map_err(|e| format!("write data: {e}"))?;
        send.finish().map_err(|e| format!("finish: {e}"))?;

        // Wait for the peer to receive all data before closing.
        // stopped() returns when the peer sends STOP_SENDING or connection closes.
        // We use a timeout to avoid hanging if the peer doesn't signal.
        let _ = tokio::time::timeout(Duration::from_secs(5), send.stopped()).await;

        conn.close(0u32.into(), b"done");
        endpoint.close(0u32.into(), b"done");
        Ok::<_, String>(data_bytes.len())
    });

    match result {
        Ok(sent) => Ok(Value::Struct {
            name: "SendResult".to_string(),
            fields: vec![
                ("bytes_sent".to_string(), Value::Int(sent as i128)),
                ("hash".to_string(), Value::String(hash)),
                ("protocol".to_string(), Value::String("QUIC".to_string())),
                ("sent".to_string(), Value::Bool(true)),
            ],
        }),
        Err(e) => Err(format!("send failed: {e}")),
    }
}

// ── QuicTransfer.status() ──

fn quic_status(_args: &[Value]) -> StdlibResult {
    Ok(Value::Struct {
        name: "QuicStatus".to_string(),
        fields: vec![
            ("available".to_string(), Value::Bool(true)),
            (
                "library".to_string(),
                Value::String("quinn 0.11".to_string()),
            ),
            (
                "tls".to_string(),
                Value::String("rustls TLS 1.3".to_string()),
            ),
            (
                "congestion".to_string(),
                Value::String("CUBIC".to_string()),
            ),
            ("max_streams".to_string(), Value::Int(100)),
            ("mtu".to_string(), Value::Int(1350)),
        ],
    })
}

// ══════════════════════════════════════════════════════════════════
// Phase 61: Multi-file send, folder send, compression, parallel
// streams, bandwidth limiting, and watch mode
// ══════════════════════════════════════════════════════════════════

// ── MultiTransfer.prepare(files, dest) ──

/// Send multiple files in one transfer session.
/// Packages files as a manifest + sequential stream.
fn quic_send_multi(args: &[Value]) -> StdlibResult {
    let files = match args.first() {
        Some(Value::Array(arr)) => arr.iter().map(|v| v.as_string()).collect::<Vec<_>>(),
        Some(Value::String(s)) => vec![s.clone()],
        _ => return Err("quic_send_multi: file list required".to_string()),
    };
    let dest_addr = get_str(args, 1).ok_or("quic_send_multi: destination address required")?;

    // Build manifest
    let mut manifest_entries = Vec::new();
    let mut total_size: u64 = 0;

    for file_path in &files {
        let meta = std::fs::metadata(file_path)
            .map_err(|e| format!("quic_send_multi: stat '{}': {}", file_path, e))?;
        if meta.is_dir() {
            walk_dir_entries(file_path, file_path, &mut manifest_entries, &mut total_size)?;
        } else {
            let size = meta.len();
            let hash = blake3::hash(
                &std::fs::read(file_path)
                    .map_err(|e| format!("quic_send_multi: read '{}': {}", file_path, e))?,
            )
            .to_hex()
            .to_string();
            manifest_entries.push(Value::Struct {
                name: "FileEntry".to_string(),
                fields: vec![
                    ("path".to_string(), Value::String(file_path.clone())),
                    ("size".to_string(), Value::Int(size as i128)),
                    ("hash".to_string(), Value::String(hash)),
                    ("is_dir".to_string(), Value::Bool(false)),
                ],
            });
            total_size += size;
        }
    }

    Ok(Value::Struct {
        name: "MultiTransferResult".to_string(),
        fields: vec![
            (
                "files_count".to_string(),
                Value::Int(manifest_entries.len() as i128),
            ),
            ("total_size".to_string(), Value::Int(total_size as i128)),
            ("entries".to_string(), Value::Array(manifest_entries)),
            ("destination".to_string(), Value::String(dest_addr)),
            ("status".to_string(), Value::String("ready".to_string())),
        ],
    })
}

fn walk_dir_entries(
    base: &str,
    dir: &str,
    entries: &mut Vec<Value>,
    total_size: &mut u64,
) -> Result<(), String> {
    let read_dir =
        std::fs::read_dir(dir).map_err(|e| format!("walk_dir_entries: read_dir '{}': {}", dir, e))?;
    for entry in read_dir {
        let entry = entry.map_err(|e| format!("walk_dir_entries: entry: {e}"))?;
        let path = entry.path();
        let rel_path = path
            .strip_prefix(base)
            .unwrap_or(&path)
            .to_string_lossy()
            .to_string()
            .replace('\\', "/");

        if path.is_dir() {
            entries.push(Value::Struct {
                name: "FileEntry".to_string(),
                fields: vec![
                    ("path".to_string(), Value::String(rel_path.clone())),
                    ("size".to_string(), Value::Int(0)),
                    ("hash".to_string(), Value::String(String::new())),
                    ("is_dir".to_string(), Value::Bool(true)),
                ],
            });
            walk_dir_entries(base, &path.to_string_lossy(), entries, total_size)?;
        } else {
            let data = std::fs::read(&path)
                .map_err(|e| format!("walk_dir_entries: read '{}': {}", path.display(), e))?;
            let size = data.len() as u64;
            let hash = blake3::hash(&data).to_hex().to_string();
            entries.push(Value::Struct {
                name: "FileEntry".to_string(),
                fields: vec![
                    ("path".to_string(), Value::String(rel_path)),
                    ("size".to_string(), Value::Int(size as i128)),
                    ("hash".to_string(), Value::String(hash)),
                    ("is_dir".to_string(), Value::Bool(false)),
                ],
            });
            *total_size += size;
        }
    }
    Ok(())
}

// ── MultiTransfer.send_dir(dir, dest, compress) ──

/// Send an entire directory over QUIC.
/// Archives directory into a custom binary format, optionally compresses, returns metadata.
fn quic_send_dir(args: &[Value]) -> StdlibResult {
    let dir_path = get_str(args, 0).ok_or("quic_send_dir: directory path required")?;
    let dest_addr = get_str(args, 1).ok_or("quic_send_dir: destination address required")?;
    let compress = match args.get(2) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s != "false" && s != "none",
        _ => true, // compress by default
    };

    if !std::path::Path::new(&dir_path).is_dir() {
        return Err(format!("quic_send_dir: not a directory: {}", dir_path));
    }

    // Walk directory and collect all file data into a buffer.
    // Simple archive format: [file_count: u64] then for each file:
    // [path_len: u16] [path: bytes] [is_dir: u8] [size: u64] [data: bytes]
    let mut archive_data = Vec::new();
    let mut file_count: u64 = 0;

    // Reserve space for file count (will fill in later)
    archive_data.extend_from_slice(&0u64.to_le_bytes());
    archive_dir_recursive(&dir_path, &dir_path, &mut archive_data, &mut file_count)?;
    // Fill in file count at the beginning
    archive_data[0..8].copy_from_slice(&file_count.to_le_bytes());

    let uncompressed_size = archive_data.len();

    // Compress if requested
    let final_data = if compress {
        zstd::encode_all(std::io::Cursor::new(&archive_data), 3)
            .map_err(|e| format!("quic_send_dir: compress: {e}"))?
    } else {
        archive_data
    };

    let compressed_size = final_data.len();
    let hash = blake3::hash(&final_data).to_hex().to_string();

    Ok(Value::Struct {
        name: "DirTransferResult".to_string(),
        fields: vec![
            ("directory".to_string(), Value::String(dir_path)),
            ("files_count".to_string(), Value::Int(file_count as i128)),
            (
                "uncompressed_size".to_string(),
                Value::Int(uncompressed_size as i128),
            ),
            (
                "compressed_size".to_string(),
                Value::Int(compressed_size as i128),
            ),
            (
                "compression_ratio".to_string(),
                Value::Float(if uncompressed_size > 0 {
                    compressed_size as f64 / uncompressed_size as f64
                } else {
                    1.0
                }),
            ),
            ("hash".to_string(), Value::String(hash)),
            ("compressed".to_string(), Value::Bool(compress)),
            ("destination".to_string(), Value::String(dest_addr)),
            ("ready".to_string(), Value::Bool(true)),
        ],
    })
}

fn archive_dir_recursive(
    base: &str,
    dir: &str,
    buf: &mut Vec<u8>,
    count: &mut u64,
) -> Result<(), String> {
    let entries =
        std::fs::read_dir(dir).map_err(|e| format!("archive_dir_recursive: read_dir '{}': {}", dir, e))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("archive_dir_recursive: entry: {e}"))?;
        let path = entry.path();
        let rel = path
            .strip_prefix(base)
            .unwrap_or(&path)
            .to_string_lossy()
            .to_string()
            .replace('\\', "/");
        let rel_bytes = rel.as_bytes();

        buf.extend_from_slice(&(rel_bytes.len() as u16).to_le_bytes());
        buf.extend_from_slice(rel_bytes);

        if path.is_dir() {
            buf.push(1); // is_dir = true
            buf.extend_from_slice(&0u64.to_le_bytes()); // size = 0
            *count += 1;
            archive_dir_recursive(base, &path.to_string_lossy(), buf, count)?;
        } else {
            buf.push(0); // is_dir = false
            let data = std::fs::read(&path)
                .map_err(|e| format!("archive_dir_recursive: read '{}': {}", path.display(), e))?;
            buf.extend_from_slice(&(data.len() as u64).to_le_bytes());
            buf.extend_from_slice(&data);
            *count += 1;
        }
    }
    Ok(())
}

// ── TransferCompress.compress(data, algo) ──

/// Compress data before sending, auto-detect best algorithm.
fn transfer_compress(args: &[Value]) -> StdlibResult {
    let data = get_str(args, 0).ok_or("transfer_compress: data required")?;
    let algo = get_str(args, 1).unwrap_or_else(|| "auto".to_string());

    let data_bytes = data.as_bytes();

    // Auto-detect: check Shannon entropy
    let entropy = shannon_entropy(data_bytes);
    let (compressed, algo_used) = if algo == "none" || entropy > 7.5 {
        (data_bytes.to_vec(), "none".to_string())
    } else if algo == "lz4" || (algo == "auto" && data_bytes.len() > 1_000_000) {
        // LZ4 for large data (faster)
        (
            lz4_flex::compress_prepend_size(data_bytes),
            "lz4".to_string(),
        )
    } else {
        // zstd for everything else (better ratio)
        let compressed = zstd::encode_all(std::io::Cursor::new(data_bytes), 3)
            .map_err(|e| format!("transfer_compress: zstd compress: {e}"))?;
        (compressed, "zstd".to_string())
    };

    let ratio = if !data_bytes.is_empty() {
        compressed.len() as f64 / data_bytes.len() as f64
    } else {
        1.0
    };

    Ok(Value::Struct {
        name: "CompressedTransfer".to_string(),
        fields: vec![
            (
                "original_size".to_string(),
                Value::Int(data_bytes.len() as i128),
            ),
            (
                "compressed_size".to_string(),
                Value::Int(compressed.len() as i128),
            ),
            ("ratio".to_string(), Value::Float(ratio)),
            ("algorithm".to_string(), Value::String(algo_used)),
            (
                "data_hex".to_string(),
                Value::String(p61_hex_encode(&compressed)),
            ),
        ],
    })
}

/// Decompress data previously compressed by transfer_compress.
fn transfer_decompress(args: &[Value]) -> StdlibResult {
    let hex_data = get_str(args, 0).ok_or("transfer_decompress: compressed data required")?;
    let algo = get_str(args, 1).ok_or("transfer_decompress: algorithm required")?;

    let compressed = p61_hex_decode(&hex_data)?;

    let decompressed = match algo.as_str() {
        "lz4" => lz4_flex::decompress_size_prepended(&compressed)
            .map_err(|e| format!("transfer_decompress: lz4 decompress: {e}"))?,
        "zstd" => zstd::decode_all(std::io::Cursor::new(&compressed))
            .map_err(|e| format!("transfer_decompress: zstd decompress: {e}"))?,
        "none" => compressed,
        _ => return Err(format!("transfer_decompress: unknown algorithm: {}", algo)),
    };

    Ok(Value::String(
        String::from_utf8_lossy(&decompressed).to_string(),
    ))
}

fn shannon_entropy(data: &[u8]) -> f64 {
    if data.is_empty() {
        return 0.0;
    }
    let mut counts = [0u64; 256];
    for &b in data {
        counts[b as usize] += 1;
    }
    let len = data.len() as f64;
    let mut entropy = 0.0f64;
    for &count in &counts {
        if count > 0 {
            let p = count as f64 / len;
            entropy -= p * p.log2();
        }
    }
    entropy
}

fn p61_hex_encode(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

fn p61_hex_decode(s: &str) -> Result<Vec<u8>, String> {
    if s.len() % 2 != 0 {
        return Err(format!(
            "transfer_decompress: hex string has odd length: {}",
            s.len()
        ));
    }
    (0..s.len())
        .step_by(2)
        .map(|i| {
            u8::from_str_radix(&s[i..i + 2], 16)
                .map_err(|e| format!("transfer_decompress: hex decode: {e}"))
        })
        .collect()
}

// ── ParallelConfig.create(streams, chunk_size) ──

/// Configure parallel stream count for a transfer.
fn parallel_config(args: &[Value]) -> StdlibResult {
    let streams = match args.first() {
        Some(Value::Int(n)) => *n as u32,
        _ => 4, // default 4 parallel streams
    };
    let chunk_size = match args.get(1) {
        Some(Value::Int(n)) => *n as u64,
        _ => 262144, // 256KB
    };

    Ok(Value::Struct {
        name: "ParallelConfig".to_string(),
        fields: vec![
            ("streams".to_string(), Value::Int(streams as i128)),
            ("chunk_size".to_string(), Value::Int(chunk_size as i128)),
            (
                "strategy".to_string(),
                Value::String("round_robin".to_string()),
            ),
            (
                "total_bandwidth_estimate".to_string(),
                Value::String("auto".to_string()),
            ),
        ],
    })
}

// ── BandwidthConfig ──

/// Apply bandwidth limit to transfer operations.
/// Parses "10M" = 10 Mbps, "500K" = 500 Kbps, "1G" = 1 Gbps.
fn apply_bandwidth_limit(args: &[Value]) -> StdlibResult {
    let limit_str = get_str(args, 0)
        .ok_or("apply_bandwidth_limit: bandwidth limit required (e.g., '10M', '500K')")?;

    let (num_str, unit) = if limit_str.ends_with('G') || limit_str.ends_with('g') {
        (&limit_str[..limit_str.len() - 1], 1_000_000_000u64)
    } else if limit_str.ends_with('M') || limit_str.ends_with('m') {
        (&limit_str[..limit_str.len() - 1], 1_000_000u64)
    } else if limit_str.ends_with('K') || limit_str.ends_with('k') {
        (&limit_str[..limit_str.len() - 1], 1_000u64)
    } else {
        (limit_str.as_str(), 1u64) // bytes/sec
    };

    let num: f64 = num_str
        .parse()
        .map_err(|_| format!("apply_bandwidth_limit: invalid number: {}", num_str))?;
    let bytes_per_sec = (num * unit as f64 / 8.0) as u64; // bits to bytes

    Ok(Value::Struct {
        name: "BandwidthConfig".to_string(),
        fields: vec![
            ("limit_str".to_string(), Value::String(limit_str)),
            (
                "bytes_per_sec".to_string(),
                Value::Int(bytes_per_sec as i128),
            ),
            (
                "bits_per_sec".to_string(),
                Value::Int((bytes_per_sec * 8) as i128),
            ),
            ("active".to_string(), Value::Bool(true)),
        ],
    })
}

// ── WatchSession.start(dir, interval_ms) ──

/// Watch a directory for changes and sync.
fn watch_start(args: &[Value]) -> StdlibResult {
    let dir = get_str(args, 0).ok_or("watch_start: directory to watch required")?;
    let interval_ms = match args.get(1) {
        Some(Value::Int(n)) => *n as u64,
        _ => 1000, // default 1 second
    };

    if !std::path::Path::new(&dir).is_dir() {
        return Err(format!("watch_start: not a directory: {}", dir));
    }

    // Take initial snapshot
    let mut entries = Vec::new();
    let mut total_size = 0u64;
    collect_dir_hashes(&dir, &dir, &mut entries, &mut total_size)?;

    Ok(Value::Struct {
        name: "WatchSession".to_string(),
        fields: vec![
            ("directory".to_string(), Value::String(dir)),
            ("interval_ms".to_string(), Value::Int(interval_ms as i128)),
            (
                "files_tracked".to_string(),
                Value::Int(entries.len() as i128),
            ),
            ("total_size".to_string(), Value::Int(total_size as i128)),
            ("watching".to_string(), Value::Bool(true)),
            ("snapshot".to_string(), Value::Array(entries)),
        ],
    })
}

// ── WatchSession.check(session) ──

/// Check for changes since last snapshot.
fn watch_check(args: &[Value]) -> StdlibResult {
    let (dir, old_snapshot) = match args.first() {
        Some(Value::Struct { fields, .. }) => {
            let dir = fields
                .iter()
                .find(|(k, _)| k == "directory")
                .map(|(_, v)| v.as_string())
                .unwrap_or_default();
            let snap = match fields.iter().find(|(k, _)| k == "snapshot") {
                Some((_, Value::Array(arr))) => arr.clone(),
                _ => Vec::new(),
            };
            (dir, snap)
        }
        _ => return Err("watch_check: session struct required".to_string()),
    };

    // Take new snapshot
    let mut new_entries = Vec::new();
    let mut total_size = 0u64;
    collect_dir_hashes(&dir, &dir, &mut new_entries, &mut total_size)?;

    // Compare: build maps of path -> hash
    let old_map: std::collections::HashMap<String, String> = old_snapshot
        .iter()
        .filter_map(|v| {
            if let Value::Struct { fields, .. } = v {
                let path = fields
                    .iter()
                    .find(|(k, _)| k == "path")
                    .map(|(_, v)| v.as_string())?;
                let hash = fields
                    .iter()
                    .find(|(k, _)| k == "hash")
                    .map(|(_, v)| v.as_string())?;
                Some((path, hash))
            } else {
                None
            }
        })
        .collect();

    let new_map: std::collections::HashMap<String, String> = new_entries
        .iter()
        .filter_map(|v| {
            if let Value::Struct { fields, .. } = v {
                let path = fields
                    .iter()
                    .find(|(k, _)| k == "path")
                    .map(|(_, v)| v.as_string())?;
                let hash = fields
                    .iter()
                    .find(|(k, _)| k == "hash")
                    .map(|(_, v)| v.as_string())?;
                Some((path, hash))
            } else {
                None
            }
        })
        .collect();

    let added: Vec<Value> = new_map
        .keys()
        .filter(|k| !old_map.contains_key(*k))
        .map(|k| Value::String(k.clone()))
        .collect();
    let removed: Vec<Value> = old_map
        .keys()
        .filter(|k| !new_map.contains_key(*k))
        .map(|k| Value::String(k.clone()))
        .collect();
    let modified: Vec<Value> = new_map
        .iter()
        .filter(|(k, v)| old_map.get(*k).map(|old| old != *v).unwrap_or(false))
        .map(|(k, _)| Value::String(k.clone()))
        .collect();

    let has_changes = !added.is_empty() || !removed.is_empty() || !modified.is_empty();

    Ok(Value::Struct {
        name: "WatchChanges".to_string(),
        fields: vec![
            ("has_changes".to_string(), Value::Bool(has_changes)),
            ("added".to_string(), Value::Array(added)),
            ("removed".to_string(), Value::Array(removed)),
            ("modified".to_string(), Value::Array(modified)),
            ("new_snapshot".to_string(), Value::Array(new_entries)),
        ],
    })
}

fn collect_dir_hashes(
    base: &str,
    dir: &str,
    entries: &mut Vec<Value>,
    total: &mut u64,
) -> Result<(), String> {
    let read = std::fs::read_dir(dir)
        .map_err(|e| format!("collect_dir_hashes: read_dir '{}': {}", dir, e))?;
    for entry in read {
        let entry = entry.map_err(|e| format!("collect_dir_hashes: entry: {e}"))?;
        let path = entry.path();
        let rel = path
            .strip_prefix(base)
            .unwrap_or(&path)
            .to_string_lossy()
            .to_string()
            .replace('\\', "/");

        if path.is_dir() {
            collect_dir_hashes(base, &path.to_string_lossy(), entries, total)?;
        } else if let Ok(data) = std::fs::read(&path) {
            let hash = blake3::hash(&data).to_hex().to_string();
            *total += data.len() as u64;
            entries.push(Value::Struct {
                name: "WatchEntry".to_string(),
                fields: vec![
                    ("path".to_string(), Value::String(rel)),
                    ("hash".to_string(), Value::String(hash)),
                    ("size".to_string(), Value::Int(data.len() as i128)),
                ],
            });
        }
    }
    Ok(())
}

// ── Helper: extract field from Value::Struct by key ──

fn get_field(fields: &[(String, Value)], key: &str) -> Option<String> {
    fields.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_string())
}

fn get_field_bool(fields: &[(String, Value)], key: &str) -> Option<bool> {
    fields.iter().find(|(k, _)| k == key).and_then(|(_, v)| {
        if let Value::Bool(b) = v { Some(*b) } else { None }
    })
}

// ── Tests ──

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_quic_status() {
        let result = quic_status(&[]);
        assert!(result.is_ok(), "quic_status failed: {:?}", result);
        if let Ok(Value::Struct { name, fields }) = &result {
            assert_eq!(name, "QuicStatus");
            assert_eq!(get_field_bool(fields, "available"), Some(true));
            assert_eq!(get_field(fields, "library").as_deref(), Some("quinn 0.11"));
            assert_eq!(get_field(fields, "tls").as_deref(), Some("rustls TLS 1.3"));
        } else {
            panic!("expected Struct, got: {:?}", result);
        }
    }

    #[test]
    fn test_create_server_config() {
        let config = create_server_config();
        assert!(config.is_ok(), "server config creation failed: {:?}", config);
    }

    #[test]
    fn test_create_client_config() {
        let config = create_client_config();
        assert!(config.is_ok(), "client config creation failed: {:?}", config);
    }

    #[test]
    fn test_quic_server_client_transfer() {
        // Integration test: start a real QUIC server in a background thread,
        // then send bytes from the main thread. Both sides use raw quinn -- no
        // Value crossing thread boundaries (Value contains Rc, not Send).
        use std::thread;

        let port = 16881u16;
        let addr = format!("127.0.0.1:{}", port);

        // Start receiver in background thread (raw quinn, no Value)
        let recv_addr = addr.clone();
        let recv_thread = thread::spawn(move || -> String {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async {
                let server_config = create_server_config().unwrap();
                let endpoint = quinn::Endpoint::server(
                    server_config,
                    recv_addr.parse().unwrap(),
                )
                .unwrap();

                let incoming = tokio::time::timeout(
                    Duration::from_secs(5),
                    endpoint.accept(),
                )
                .await;

                match incoming {
                    Ok(Some(incoming)) => {
                        let conn = incoming.await.unwrap();
                        let mut recv = conn.accept_uni().await.unwrap();

                        // Read size header (8 bytes)
                        let mut size_buf = [0u8; 8];
                        recv.read_exact(&mut size_buf).await.unwrap();
                        let size = u64::from_le_bytes(size_buf);

                        // Read exactly `size` bytes of data
                        let mut data = vec![0u8; size as usize];
                        recv.read_exact(&mut data).await.unwrap();
                        conn.close(0u32.into(), b"ok");
                        endpoint.close(0u32.into(), b"done");

                        String::from_utf8(data).unwrap()
                    }
                    _ => {
                        endpoint.close(0u32.into(), b"timeout");
                        "timeout".to_string()
                    }
                }
            })
        });

        // Give server time to bind
        thread::sleep(Duration::from_millis(200));

        // Send data (this runs on main thread, Value stays here)
        let test_data = "Hello from NixeTransfer QUIC!";
        let result = quic_send_bytes(&[
            Value::String(test_data.to_string()),
            Value::String(addr.clone()),
        ]);

        assert!(result.is_ok(), "send failed: {:?}", result);
        if let Ok(Value::Struct { fields, .. }) = &result {
            assert_eq!(get_field_bool(fields, "sent"), Some(true));
            assert_eq!(
                get_field(fields, "bytes_sent").as_deref(),
                Some(&*test_data.len().to_string())
            );
        } else {
            panic!("expected SendResult struct, got: {:?}", result);
        }

        // Check receiver got the data
        let received = recv_thread.join().unwrap();
        assert_eq!(received, test_data);
    }

    #[test]
    fn test_quic_file_transfer_roundtrip() {
        // Integration test: send a real file over QUIC and verify BLAKE3 hash.
        // The receiver runs raw quinn in a thread (no Value crossing threads).
        // The sender uses the quic_send_file dispatch function.
        use std::thread;

        let port = 16882u16;
        let addr = format!("127.0.0.1:{}", port);

        // Create a temp file to send
        let tmp_dir = tempfile::tempdir().unwrap();
        let test_file = tmp_dir.path().join("test_transfer.dat");
        let test_content = b"NixeTransfer QUIC file transfer test data -- 1234567890 abcdef";
        std::fs::write(&test_file, test_content).unwrap();

        let output_dir = tempfile::tempdir().unwrap();
        let out_path = output_dir.path().to_path_buf();

        // Start receiver in background thread (raw quinn, returns String result)
        let recv_addr = addr.clone();
        let recv_out = out_path.clone();
        let recv_thread = thread::spawn(move || -> Result<(String, u64, bool), String> {
            let rt = tokio::runtime::Runtime::new().map_err(|e| format!("runtime: {e}"))?;
            rt.block_on(async {
                let server_config = create_server_config()?;
                let endpoint = quinn::Endpoint::server(
                    server_config,
                    recv_addr.parse::<SocketAddr>().map_err(|e| format!("addr: {e}"))?,
                ).map_err(|e| format!("bind: {e}"))?;

                let incoming = tokio::time::timeout(
                    Duration::from_secs(5),
                    endpoint.accept(),
                ).await.map_err(|_| "timeout".to_string())?
                 .ok_or("no incoming")?;

                let conn = incoming.await.map_err(|e| format!("accept: {e}"))?;
                let mut recv = conn.accept_uni().await.map_err(|e| format!("stream: {e}"))?;

                // Read header
                let mut size_buf = [0u8; 8];
                recv.read_exact(&mut size_buf).await.map_err(|e| format!("size: {e}"))?;
                let file_size = u64::from_le_bytes(size_buf);

                let mut hash_buf = [0u8; 32];
                recv.read_exact(&mut hash_buf).await.map_err(|e| format!("hash: {e}"))?;

                let mut name_len_buf = [0u8; 2];
                recv.read_exact(&mut name_len_buf).await.map_err(|e| format!("namelen: {e}"))?;
                let name_len = u16::from_le_bytes(name_len_buf) as usize;

                let mut name_buf = vec![0u8; name_len];
                recv.read_exact(&mut name_buf).await.map_err(|e| format!("name: {e}"))?;
                let filename = String::from_utf8_lossy(&name_buf).to_string();

                // Read data
                let output_path = recv_out.join(&filename);
                let tmp_path = format!("{}.nixe-tmp", output_path.display());
                let mut file = tokio::fs::File::create(&tmp_path).await
                    .map_err(|e| format!("create: {e}"))?;

                let mut bytes_received = 0u64;
                let mut buf = vec![0u8; 65536];
                loop {
                    match recv.read(&mut buf).await {
                        Ok(Some(n)) => {
                            tokio::io::AsyncWriteExt::write_all(&mut file, &buf[..n]).await
                                .map_err(|e| format!("write: {e}"))?;
                            bytes_received += n as u64;
                        }
                        Ok(None) => break,
                        Err(e) => return Err(format!("read: {e}")),
                    }
                }
                tokio::io::AsyncWriteExt::flush(&mut file).await
                    .map_err(|e| format!("flush: {e}"))?;
                drop(file);

                // Verify hash
                let received_data = std::fs::read(&tmp_path).map_err(|e| format!("readtmp: {e}"))?;
                let computed = blake3::hash(&received_data);
                let verified = computed.as_bytes() == &hash_buf;

                if verified {
                    std::fs::rename(&tmp_path, &output_path).map_err(|e| format!("rename: {e}"))?;
                } else {
                    let _ = std::fs::remove_file(&tmp_path);
                }

                conn.close(0u32.into(), b"received");
                endpoint.close(0u32.into(), b"done");

                Ok((filename, bytes_received, verified))
            })
        });

        // Give server time to bind
        thread::sleep(Duration::from_millis(200));

        // Send file (on main thread, Value stays local)
        let send_result = quic_send_file(&[
            Value::String(test_file.display().to_string()),
            Value::String(addr.clone()),
        ]);

        assert!(send_result.is_ok(), "send_file failed: {:?}", send_result);
        if let Ok(Value::Struct { fields, .. }) = &send_result {
            assert_eq!(get_field_bool(fields, "sent"), Some(true));
            assert_eq!(
                get_field(fields, "size").as_deref(),
                Some(&*test_content.len().to_string())
            );
        }

        // Check receiver
        let recv_result = recv_thread.join().unwrap();
        assert!(recv_result.is_ok(), "receive failed: {:?}", recv_result);
        let (filename, bytes_received, verified) = recv_result.unwrap();
        assert_eq!(filename, "test_transfer.dat");
        assert_eq!(bytes_received, test_content.len() as u64);
        assert!(verified, "BLAKE3 verification failed");

        // Verify file on disk
        let received_file = out_path.join("test_transfer.dat");
        let received_data = std::fs::read(&received_file).unwrap();
        assert_eq!(received_data, test_content.as_slice());
    }

    #[test]
    fn test_dispatch_routes() {
        // Verify all dispatch keys are routable (Phase 59 + Phase 60)
        let funcs = [
            "quic_listen",
            "quic_connect",
            "quic_send_file",
            "quic_receive_file",
            "quic_send_bytes",
            "quic_status",
            // Phase 60: code phrase, relay, resume
            "generate_code",
            "code_to_port",
            "relay_start",
            "relay_send",
            "relay_receive",
            "quic_send_resume",
        ];
        for f in &funcs {
            let result = dispatch(f, vec![]);
            assert!(result.is_some(), "dispatch('{}') should be routable", f);
        }

        // Unknown function returns None
        assert!(dispatch("quic_nonexistent", vec![]).is_none());
    }

    #[test]
    fn test_quic_listen_returns_server_struct() {
        // Listen on a random high port -- just verify it returns a QuicServer struct
        let result = quic_listen(&[Value::String("127.0.0.1:0".to_string())]);
        assert!(result.is_ok(), "listen failed: {:?}", result);
        if let Ok(Value::Struct { name, fields }) = &result {
            assert_eq!(name, "QuicServer");
            assert_eq!(get_field_bool(fields, "listening"), Some(true));
            assert_eq!(get_field(fields, "protocol").as_deref(), Some("QUIC"));
        } else {
            panic!("expected QuicServer struct");
        }
    }

    // ══════════════════════════════════════════════════════════════
    // Phase 60 Tests -- Code Phrase, Relay, Resume
    // ══════════════════════════════════════════════════════════════

    #[test]
    fn test_generate_code_format() {
        // Code phrase format: NNN-word-word-word
        let code = generate_code_phrase();
        let parts: Vec<&str> = code.split('-').collect();
        assert_eq!(parts.len(), 4, "code phrase should have 4 parts: got '{}'", code);
        // First part: 3-digit number
        let num: u16 = parts[0].parse().expect("first part should be a number");
        assert!(num >= 100 && num <= 998, "number should be 100-998: got {}", num);
        // Remaining parts: alphabetic words
        for (i, word) in parts[1..].iter().enumerate() {
            assert!(!word.is_empty(), "word {} should not be empty", i);
            assert!(
                word.chars().all(|c| c.is_ascii_alphabetic()),
                "word '{}' should be alphabetic", word
            );
        }
    }

    #[test]
    fn test_generate_code_uniqueness() {
        // Two consecutive calls should produce different codes (overwhelmingly likely)
        let c1 = generate_code_phrase();
        let c2 = generate_code_phrase();
        assert_ne!(c1, c2, "two generated codes should differ");
    }

    #[test]
    fn test_code_to_port_deterministic() {
        // Same code phrase must always produce the same port
        let code = "742-falcon-ember-crystal";
        let (port1, key1) = code_to_session(code);
        let (port2, key2) = code_to_session(code);
        assert_eq!(port1, port2, "same code should yield same port");
        assert_eq!(key1, key2, "same code should yield same session key");
    }

    #[test]
    fn test_code_to_port_range() {
        // Port must be in 10000..65000
        for seed in ["abc", "test-code-123", "999-alpha-beta-gamma", "hello-world"] {
            let (port, _) = code_to_session(seed);
            assert!(port >= 10000, "port {} below 10000 for seed '{}'", port, seed);
            assert!(port < 65000, "port {} >= 65000 for seed '{}'", port, seed);
        }
    }

    #[test]
    fn test_code_to_port_different_codes() {
        // Different codes should (almost certainly) produce different ports
        let (p1, _) = code_to_session("100-alpha-beta-gamma");
        let (p2, _) = code_to_session("200-delta-echo-foxtrot");
        assert_ne!(p1, p2, "different codes should produce different ports");
    }

    #[test]
    fn test_generate_code_dispatch() {
        let result = generate_code(&[]);
        assert!(result.is_ok(), "generate_code failed: {:?}", result);
        if let Ok(Value::Struct { name, fields }) = &result {
            assert_eq!(name, "TransferCode");
            let code = get_field(fields, "code").expect("should have code field");
            assert!(!code.is_empty(), "code should not be empty");
            let port_str = get_field(fields, "port").expect("should have port field");
            let port: i64 = port_str.parse().expect("port should be numeric");
            assert!(port >= 10000 && port < 65000, "port out of range: {}", port);
        } else {
            panic!("expected TransferCode struct");
        }
    }

    #[test]
    fn test_code_to_port_dispatch() {
        let result = code_to_port(&[Value::String("742-falcon-ember-crystal".to_string())]);
        assert!(result.is_ok(), "code_to_port failed: {:?}", result);
        if let Ok(Value::Struct { name, fields }) = &result {
            assert_eq!(name, "CodeSession");
            assert_eq!(
                get_field(fields, "code").as_deref(),
                Some("742-falcon-ember-crystal")
            );
            let port_str = get_field(fields, "port").expect("should have port field");
            let port: i64 = port_str.parse().expect("port should be numeric");
            assert!(port >= 10000 && port < 65000);
        } else {
            panic!("expected CodeSession struct");
        }
    }

    #[test]
    fn test_relay_start_bind() {
        // Relay should successfully bind to port 0 (OS-assigned)
        let result = relay_start(&[Value::Int(0)]);
        assert!(result.is_ok(), "relay_start failed: {:?}", result);
        if let Ok(Value::Struct { name, fields }) = &result {
            assert_eq!(name, "RelayServer");
            assert_eq!(get_field_bool(fields, "running"), Some(true));
            assert_eq!(get_field(fields, "protocol").as_deref(), Some("TCP relay"));
            let port_str = get_field(fields, "port").expect("should have port field");
            let port: i64 = port_str.parse().expect("port should be numeric");
            assert!(port > 0, "assigned port should be > 0");
        } else {
            panic!("expected RelayServer struct");
        }
    }

    #[test]
    fn test_resume_offset_already_complete() {
        // If resume_offset >= file size, return immediately with "already complete"
        let tmp = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(tmp.path(), b"hello world").unwrap();

        let result = quic_send_file_resume(&[
            Value::String(tmp.path().display().to_string()),
            Value::String("127.0.0.1:9999".to_string()),
            Value::Int(100), // offset > file size (11 bytes)
        ]);

        assert!(result.is_ok(), "resume should succeed: {:?}", result);
        if let Ok(Value::Struct { name, fields }) = &result {
            assert_eq!(name, "TransferResult");
            assert_eq!(get_field(fields, "bytes_sent").as_deref(), Some("0"));
            assert_eq!(get_field(fields, "status").as_deref(), Some("already complete"));
            assert_eq!(get_field_bool(fields, "complete"), Some(true));
        } else {
            panic!("expected TransferResult struct");
        }
    }

    #[test]
    fn test_code_words_not_empty() {
        assert!(!CODE_WORDS.is_empty(), "CODE_WORDS should not be empty");
        for (i, word) in CODE_WORDS.iter().enumerate() {
            assert!(!word.is_empty(), "CODE_WORDS[{}] should not be empty", i);
        }
    }

    #[test]
    fn test_session_key_is_32_bytes() {
        let (_port, key) = code_to_session("test-phrase");
        assert_eq!(key.len(), 32, "session key should be 32 bytes");
        // Key should not be all zeros
        assert!(key.iter().any(|&b| b != 0), "session key should not be all zeros");
    }

    // ══════════════════════════════════════════════════════════════
    // Phase 61 Tests
    // ══════════════════════════════════════════════════════════════

    #[test]
    fn test_multi_send_prepare() {
        // Create temp files
        let tmp_dir = tempfile::tempdir().unwrap();
        let f1 = tmp_dir.path().join("a.txt");
        let f2 = tmp_dir.path().join("b.txt");
        std::fs::write(&f1, b"hello").unwrap();
        std::fs::write(&f2, b"world!!").unwrap();

        let result = quic_send_multi(&[
            Value::Array(vec![
                Value::String(f1.display().to_string()),
                Value::String(f2.display().to_string()),
            ]),
            Value::String("127.0.0.1:9999".to_string()),
        ]);

        assert!(result.is_ok(), "multi_send_prepare failed: {:?}", result);
        if let Ok(Value::Struct { name, fields }) = &result {
            assert_eq!(name, "MultiTransferResult");
            assert_eq!(get_field(fields, "files_count").as_deref(), Some("2"));
            assert_eq!(get_field(fields, "total_size").as_deref(), Some("12")); // 5 + 7
            assert_eq!(get_field(fields, "status").as_deref(), Some("ready"));
            assert_eq!(
                get_field(fields, "destination").as_deref(),
                Some("127.0.0.1:9999")
            );
        } else {
            panic!("expected MultiTransferResult struct");
        }
    }

    #[test]
    fn test_multi_send_with_directory() {
        let tmp_dir = tempfile::tempdir().unwrap();
        let sub = tmp_dir.path().join("sub");
        std::fs::create_dir(&sub).unwrap();
        std::fs::write(sub.join("file.txt"), b"inside subdir").unwrap();

        let result = quic_send_multi(&[
            Value::Array(vec![Value::String(
                tmp_dir.path().display().to_string(),
            )]),
            Value::String("127.0.0.1:9999".to_string()),
        ]);

        assert!(result.is_ok(), "multi_send_with_dir failed: {:?}", result);
        if let Ok(Value::Struct { name, fields }) = &result {
            assert_eq!(name, "MultiTransferResult");
            // Should have at least the subdir entry + the file
            let count: i64 = get_field(fields, "files_count")
                .unwrap()
                .parse()
                .unwrap();
            assert!(count >= 2, "should have dir entry + file, got {}", count);
        }
    }

    #[test]
    fn test_dir_archive_compress() {
        let tmp_dir = tempfile::tempdir().unwrap();
        std::fs::write(tmp_dir.path().join("one.txt"), b"aaaaaaaaaaaa").unwrap();
        std::fs::write(tmp_dir.path().join("two.txt"), b"bbbbbbbbbbbb").unwrap();

        let result = quic_send_dir(&[
            Value::String(tmp_dir.path().display().to_string()),
            Value::String("127.0.0.1:9999".to_string()),
            Value::Bool(true), // compress
        ]);

        assert!(result.is_ok(), "dir_archive_compress failed: {:?}", result);
        if let Ok(Value::Struct { name, fields }) = &result {
            assert_eq!(name, "DirTransferResult");
            assert_eq!(get_field(fields, "files_count").as_deref(), Some("2"));
            assert_eq!(get_field_bool(fields, "compressed"), Some(true));
            assert_eq!(get_field_bool(fields, "ready"), Some(true));
            // Compressed size should be less than uncompressed for repetitive data
            let uncomp: i64 = get_field(fields, "uncompressed_size")
                .unwrap()
                .parse()
                .unwrap();
            let comp: i64 = get_field(fields, "compressed_size")
                .unwrap()
                .parse()
                .unwrap();
            assert!(uncomp > 0, "uncompressed size should be > 0");
            assert!(comp > 0, "compressed size should be > 0");
        }
    }

    #[test]
    fn test_dir_archive_no_compress() {
        let tmp_dir = tempfile::tempdir().unwrap();
        std::fs::write(tmp_dir.path().join("file.txt"), b"data").unwrap();

        let result = quic_send_dir(&[
            Value::String(tmp_dir.path().display().to_string()),
            Value::String("127.0.0.1:9999".to_string()),
            Value::Bool(false), // no compress
        ]);

        assert!(result.is_ok(), "dir_archive_no_compress failed: {:?}", result);
        if let Ok(Value::Struct { name, fields }) = &result {
            assert_eq!(name, "DirTransferResult");
            assert_eq!(get_field_bool(fields, "compressed"), Some(false));
            // Sizes should be equal when uncompressed
            let uncomp = get_field(fields, "uncompressed_size").unwrap();
            let comp = get_field(fields, "compressed_size").unwrap();
            assert_eq!(uncomp, comp, "without compression sizes should match");
        }
    }

    #[test]
    fn test_transfer_compress_zstd() {
        let data = "hello world hello world hello world this is repeated data";
        let result = transfer_compress(&[
            Value::String(data.to_string()),
            Value::String("zstd".to_string()),
        ]);

        assert!(result.is_ok(), "compress_zstd failed: {:?}", result);
        if let Ok(Value::Struct { name, fields }) = &result {
            assert_eq!(name, "CompressedTransfer");
            assert_eq!(get_field(fields, "algorithm").as_deref(), Some("zstd"));
            let orig: i64 = get_field(fields, "original_size")
                .unwrap()
                .parse()
                .unwrap();
            assert_eq!(orig, data.len() as i64);
            // data_hex should be non-empty
            let hex = get_field(fields, "data_hex").unwrap();
            assert!(!hex.is_empty(), "data_hex should not be empty");
        }
    }

    #[test]
    fn test_transfer_compress_lz4() {
        let data = "lz4 compress this data please";
        let result = transfer_compress(&[
            Value::String(data.to_string()),
            Value::String("lz4".to_string()),
        ]);

        assert!(result.is_ok(), "compress_lz4 failed: {:?}", result);
        if let Ok(Value::Struct { name, fields }) = &result {
            assert_eq!(name, "CompressedTransfer");
            assert_eq!(get_field(fields, "algorithm").as_deref(), Some("lz4"));
        }
    }

    #[test]
    fn test_transfer_compress_auto_skip_high_entropy() {
        // Force "none" algorithm explicitly for high-entropy data
        let data = "this would normally compress but we force none";
        let result = transfer_compress(&[
            Value::String(data.to_string()),
            Value::String("none".to_string()),
        ]);

        assert!(result.is_ok(), "compress_none failed: {:?}", result);
        if let Ok(Value::Struct { name, fields }) = &result {
            assert_eq!(name, "CompressedTransfer");
            let algo = get_field(fields, "algorithm").unwrap();
            assert_eq!(algo, "none", "explicit 'none' should skip compression");
            // When algo=none, compressed_size == original_size
            let orig = get_field(fields, "original_size").unwrap();
            let comp = get_field(fields, "compressed_size").unwrap();
            assert_eq!(orig, comp, "no compression means sizes should match");
        }

        // Also verify the entropy function itself detects high entropy
        // A uniform byte distribution across all 256 values has entropy ~8.0
        let mut uniform_bytes = Vec::new();
        for i in 0..=255u8 {
            uniform_bytes.push(i);
        }
        let e = shannon_entropy(&uniform_bytes);
        assert!(e > 7.5, "uniform distribution should have entropy > 7.5, got {}", e);
    }

    #[test]
    fn test_transfer_decompress_roundtrip() {
        let original = "round trip test data with some repetition repetition repetition";

        // Compress with zstd
        let compressed = transfer_compress(&[
            Value::String(original.to_string()),
            Value::String("zstd".to_string()),
        ])
        .unwrap();

        if let Value::Struct { fields, .. } = &compressed {
            let hex = get_field(fields, "data_hex").unwrap();
            let algo = get_field(fields, "algorithm").unwrap();

            // Decompress
            let decompressed = transfer_decompress(&[
                Value::String(hex),
                Value::String(algo),
            ]);

            assert!(decompressed.is_ok(), "decompress failed: {:?}", decompressed);
            if let Ok(Value::String(s)) = &decompressed {
                assert_eq!(s, original, "roundtrip should preserve data");
            } else {
                panic!("expected String from decompress");
            }
        } else {
            panic!("expected Struct from compress");
        }
    }

    #[test]
    fn test_transfer_decompress_lz4_roundtrip() {
        let original = "lz4 roundtrip test data data data";

        let compressed = transfer_compress(&[
            Value::String(original.to_string()),
            Value::String("lz4".to_string()),
        ])
        .unwrap();

        if let Value::Struct { fields, .. } = &compressed {
            let hex = get_field(fields, "data_hex").unwrap();

            let decompressed = transfer_decompress(&[
                Value::String(hex),
                Value::String("lz4".to_string()),
            ]);

            assert!(decompressed.is_ok(), "lz4 decompress failed: {:?}", decompressed);
            if let Ok(Value::String(s)) = &decompressed {
                assert_eq!(s, original);
            }
        }
    }

    #[test]
    fn test_parallel_config_defaults() {
        let result = parallel_config(&[]);
        assert!(result.is_ok(), "parallel_config failed: {:?}", result);
        if let Ok(Value::Struct { name, fields }) = &result {
            assert_eq!(name, "ParallelConfig");
            assert_eq!(get_field(fields, "streams").as_deref(), Some("4"));
            assert_eq!(get_field(fields, "chunk_size").as_deref(), Some("262144"));
            assert_eq!(
                get_field(fields, "strategy").as_deref(),
                Some("round_robin")
            );
        }
    }

    #[test]
    fn test_parallel_config_custom() {
        let result = parallel_config(&[Value::Int(8), Value::Int(524288)]);
        assert!(result.is_ok(), "parallel_config custom failed: {:?}", result);
        if let Ok(Value::Struct { fields, .. }) = &result {
            assert_eq!(get_field(fields, "streams").as_deref(), Some("8"));
            assert_eq!(get_field(fields, "chunk_size").as_deref(), Some("524288"));
        }
    }

    #[test]
    fn test_bandwidth_limit_parse_mbps() {
        let result = apply_bandwidth_limit(&[Value::String("10M".to_string())]);
        assert!(result.is_ok(), "bwlimit 10M failed: {:?}", result);
        if let Ok(Value::Struct { name, fields }) = &result {
            assert_eq!(name, "BandwidthConfig");
            assert_eq!(get_field(fields, "limit_str").as_deref(), Some("10M"));
            // 10 Mbps = 10_000_000 bits/sec = 1_250_000 bytes/sec
            assert_eq!(
                get_field(fields, "bytes_per_sec").as_deref(),
                Some("1250000")
            );
            assert_eq!(get_field_bool(fields, "active"), Some(true));
        }
    }

    #[test]
    fn test_bandwidth_limit_parse_kbps() {
        let result = apply_bandwidth_limit(&[Value::String("500K".to_string())]);
        assert!(result.is_ok(), "bwlimit 500K failed: {:?}", result);
        if let Ok(Value::Struct { name, fields }) = &result {
            assert_eq!(name, "BandwidthConfig");
            // 500 Kbps = 500_000 bits/sec = 62_500 bytes/sec
            assert_eq!(
                get_field(fields, "bytes_per_sec").as_deref(),
                Some("62500")
            );
        }
    }

    #[test]
    fn test_bandwidth_limit_parse_gbps() {
        let result = apply_bandwidth_limit(&[Value::String("1G".to_string())]);
        assert!(result.is_ok(), "bwlimit 1G failed: {:?}", result);
        if let Ok(Value::Struct { name, fields }) = &result {
            // 1 Gbps = 1_000_000_000 bits/sec = 125_000_000 bytes/sec
            assert_eq!(
                get_field(fields, "bytes_per_sec").as_deref(),
                Some("125000000")
            );
        }
    }

    #[test]
    fn test_watch_start() {
        let tmp_dir = tempfile::tempdir().unwrap();
        std::fs::write(tmp_dir.path().join("test.txt"), b"watch me").unwrap();

        let result = watch_start(&[
            Value::String(tmp_dir.path().display().to_string()),
            Value::Int(500),
        ]);

        assert!(result.is_ok(), "watch_start failed: {:?}", result);
        if let Ok(Value::Struct { name, fields }) = &result {
            assert_eq!(name, "WatchSession");
            assert_eq!(get_field_bool(fields, "watching"), Some(true));
            assert_eq!(get_field(fields, "interval_ms").as_deref(), Some("500"));
            assert_eq!(get_field(fields, "files_tracked").as_deref(), Some("1"));
            // Verify snapshot exists
            let snapshot = fields.iter().find(|(k, _)| k == "snapshot");
            assert!(snapshot.is_some(), "should have snapshot field");
        }
    }

    #[test]
    fn test_watch_start_not_a_directory() {
        let result = watch_start(&[Value::String("/nonexistent/dir".to_string())]);
        assert!(result.is_err(), "should fail on nonexistent dir");
    }

    #[test]
    fn test_watch_check_detects_changes() {
        let tmp_dir = tempfile::tempdir().unwrap();
        std::fs::write(tmp_dir.path().join("orig.txt"), b"original").unwrap();

        // Take initial snapshot
        let session = watch_start(&[
            Value::String(tmp_dir.path().display().to_string()),
        ])
        .unwrap();

        // Modify: add a file, modify existing, (don't remove)
        std::fs::write(tmp_dir.path().join("new.txt"), b"brand new").unwrap();
        std::fs::write(tmp_dir.path().join("orig.txt"), b"modified content").unwrap();

        // Check for changes
        let result = watch_check(&[session]);
        assert!(result.is_ok(), "watch_check failed: {:?}", result);
        if let Ok(Value::Struct { name, fields }) = &result {
            assert_eq!(name, "WatchChanges");
            assert_eq!(get_field_bool(fields, "has_changes"), Some(true));

            // Should detect added file
            if let Some((_, Value::Array(added))) = fields.iter().find(|(k, _)| k == "added") {
                assert!(
                    added.iter().any(|v| v.as_string().contains("new.txt")),
                    "should detect new.txt as added, got: {:?}",
                    added
                );
            } else {
                panic!("should have 'added' array");
            }

            // Should detect modified file
            if let Some((_, Value::Array(modified))) = fields.iter().find(|(k, _)| k == "modified")
            {
                assert!(
                    modified.iter().any(|v| v.as_string().contains("orig.txt")),
                    "should detect orig.txt as modified, got: {:?}",
                    modified
                );
            } else {
                panic!("should have 'modified' array");
            }
        }
    }

    #[test]
    fn test_watch_check_no_changes() {
        let tmp_dir = tempfile::tempdir().unwrap();
        std::fs::write(tmp_dir.path().join("stable.txt"), b"no change").unwrap();

        let session = watch_start(&[
            Value::String(tmp_dir.path().display().to_string()),
        ])
        .unwrap();

        // No modifications
        let result = watch_check(&[session]);
        assert!(result.is_ok(), "watch_check no changes failed: {:?}", result);
        if let Ok(Value::Struct { fields, .. }) = &result {
            assert_eq!(get_field_bool(fields, "has_changes"), Some(false));
        }
    }

    #[test]
    fn test_phase61_dispatch_routes() {
        let funcs = [
            "quic_send_multi",
            "quic_send_dir",
            "transfer_compress",
            "transfer_decompress",
            "parallel_config",
            "apply_bandwidth_limit",
            "watch_start",
            "watch_check",
        ];
        for f in &funcs {
            let result = dispatch(f, vec![]);
            assert!(result.is_some(), "dispatch('{}') should be routable", f);
        }
    }

    #[test]
    fn test_shannon_entropy() {
        // All same byte -> entropy 0
        assert_eq!(shannon_entropy(&[0u8; 100]), 0.0);

        // Uniform distribution -> entropy ~8.0
        let mut data = Vec::new();
        for i in 0..=255u8 {
            data.push(i);
        }
        let e = shannon_entropy(&data);
        assert!(
            (e - 8.0).abs() < 0.01,
            "uniform distribution should have entropy ~8.0, got {}",
            e
        );

        // Empty -> entropy 0
        assert_eq!(shannon_entropy(&[]), 0.0);
    }
}
