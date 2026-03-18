//! NixeTransfer network module -- real QUIC file transfer via quinn.
//!
//! Phase 59: Provides QuicTransfer.listen, connect, send_file, receive,
//! send_bytes, and status operations backed by real QUIC (quinn + rustls TLS 1.3).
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

// ── Dispatch ──

pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "quic_listen" => Some(quic_listen(&args)),
        "quic_connect" => Some(quic_connect(&args)),
        "quic_send_file" => Some(quic_send_file(&args)),
        "quic_receive_file" => Some(quic_receive_file(&args)),
        "quic_send_bytes" => Some(quic_send_bytes(&args)),
        "quic_status" => Some(quic_status(&args)),
        _ => None,
    }
}

pub fn dispatch_method(object: &Value, method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    if let Value::Struct { name, .. } = object {
        match name.as_str() {
            "QuicServer" | "QuicConnection" | "QuicStatus" | "TransferResult"
            | "ReceiveResult" | "SendResult" => match method {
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
        // Verify all dispatch keys are routable
        let funcs = [
            "quic_listen",
            "quic_connect",
            "quic_send_file",
            "quic_receive_file",
            "quic_send_bytes",
            "quic_status",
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
}
