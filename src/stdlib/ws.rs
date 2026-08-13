//! Standard library: `tallow.ws` — WebSocket client for real-time data feeds.
//!
//! Connects to WebSocket servers and receives streaming messages.
//! Supports text and binary frames.
//!
//! # API
//! - `WS.connect(url)` — connect to a WebSocket server
//! - `ws.recv()` — receive next message (blocking with timeout)
//! - `ws.recv_all(limit)` — receive all available messages
//! - `ws.send(text)` — send a text message
//! - `ws.close()` — close the connection

use super::StdlibResult;
use crate::interp::{type_name, Value};

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use base64::Engine;

/// Simple WebSocket frame parser (RFC 6455)
struct WebSocket {
    stream: TcpStream,
    url: String,
    recv_buffer: VecDeque<Vec<u8>>,
}

impl WebSocket {
    fn connect(url: &str) -> Result<Self, String> {
        // Parse ws:// or wss:// URL
        let (host, port, path, use_tls) = parse_ws_url(url)?;
        let addr = format!("{}:{}", host, port);

        let stream = TcpStream::connect_timeout(
            &addr.parse().map_err(|e| format!("invalid address: {e}"))?,
            Duration::from_secs(10),
        ).map_err(|e| format!("connect: {e}"))?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))
            .map_err(|e| format!("timeout: {e}"))?;

        // TODO: TLS upgrade for wss:// — for now, ws:// only
        if use_tls {
            return Err("wss:// (TLS WebSocket) not yet supported".into());
        }

        // Send WebSocket upgrade handshake
        let key = generate_ws_key();
        let handshake = format!(
            "GET {} HTTP/1.1\r\nHost: {}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {}\r\nSec-WebSocket-Version: 13\r\n\r\n",
            path, host, key
        );

        let mut s = stream.try_clone().map_err(|e| format!("clone: {e}"))?;
        s.write_all(handshake.as_bytes()).map_err(|e| format!("handshake write: {e}"))?;

        // Read handshake response
        let mut response = String::new();
        let mut buf = [0u8; 1];
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            s.read_exact(&mut buf).map_err(|e| format!("handshake read: {e}"))?;
            response.push(buf[0] as char);
            if response.ends_with("\r\n\r\n") {
                break;
            }
        }

        if !response.contains("101") && !response.contains("Switching Protocols") {
            return Err(format!("WebSocket handshake failed: {}", response.lines().next().unwrap_or("")));
        }

        Ok(WebSocket { stream, url: url.to_string(), recv_buffer: VecDeque::new() })
    }

    fn recv_timeout(&mut self, timeout_ms: u64) -> Result<Option<String>, String> {
        // Check buffer first
        if let Some(data) = self.recv_buffer.pop_front() {
            return Ok(Some(String::from_utf8_lossy(&data).to_string()));
        }

        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        self.stream.set_read_timeout(Some(Duration::from_millis(100)))
            .map_err(|e| format!("timeout: {e}"))?;

        loop {
            match self.read_frame() {
                Ok(Some(data)) => {
                    if data.len() > 0 {
                        return Ok(Some(String::from_utf8_lossy(&data).to_string()));
                    }
                }
                Ok(None) => return Ok(None),
                Err(e) => {
                    if Instant::now() >= deadline {
                        return Ok(None);
                    }
                    // Timeout or partial frame — retry
                    if !e.contains("timeout") && !e.contains("WouldBlock") {
                        return Err(e);
                    }
                }
            }
            if Instant::now() >= deadline {
                return Ok(None);
            }
        }
    }

    fn recv_all(&mut self, limit: usize) -> Result<Vec<String>, String> {
        let mut messages = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(5);

        while messages.len() < limit && Instant::now() < deadline {
            match self.recv_timeout(500) {
                Ok(Some(msg)) => messages.push(msg),
                Ok(None) => break,
                Err(e) => return Err(e),
            }
        }
        Ok(messages)
    }

    fn send_text(&mut self, text: &str) -> Result<(), String> {
        let mut frame = Vec::new();
        frame.push(0x81); // FIN + text opcode

        let len = text.len();
        if len < 126 {
            frame.push(len as u8);
        } else if len <= 65535 {
            frame.push(126);
            frame.extend_from_slice(&(len as u16).to_be_bytes());
        } else {
            frame.push(127);
            frame.extend_from_slice(&(len as u64).to_be_bytes());
        }

        frame.extend_from_slice(text.as_bytes());
        self.stream.write_all(&frame).map_err(|e| format!("send: {e}"))
    }

    fn read_frame(&mut self) -> Result<Option<Vec<u8>>, String> {
        let mut header = [0u8; 2];
        match self.stream.read_exact(&mut header) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => {
                return Err("timeout".into());
            }
            Err(e) => return Err(format!("read header: {e}")),
        }

        let opcode = header[0] & 0x0F;
        match opcode {
            0x8 => return Ok(None), // close frame
            0x9 => return Ok(Some(Vec::new())), // ping — ignore for now
            _ => {}
        }

        let mut len = (header[1] & 0x7F) as u64;

        if len == 126 {
            let mut ext = [0u8; 2];
            self.stream.read_exact(&mut ext).map_err(|e| format!("ext len: {e}"))?;
            len = u16::from_be_bytes(ext) as u64;
        } else if len == 127 {
            let mut ext = [0u8; 8];
            self.stream.read_exact(&mut ext).map_err(|e| format!("ext len: {e}"))?;
            len = u64::from_be_bytes(ext);
        }

        let mut mask = [0u8; 4];
        self.stream.read_exact(&mut mask).map_err(|e| format!("mask: {e}"))?;

        let mut data = vec![0u8; len as usize];
        self.stream.read_exact(&mut data).map_err(|e| format!("payload: {e}"))?;

        // Unmask
        for i in 0..data.len() {
            data[i] ^= mask[i % 4];
        }

        Ok(Some(data))
    }
}

fn parse_ws_url(url: &str) -> Result<(String, u16, String, bool), String> {
    let use_tls = url.starts_with("wss://");
    let stripped = url.trim_start_matches("wss://").trim_start_matches("ws://");
    let (host_port, path) = stripped.split_once('/').unwrap_or((stripped, ""));
    let (host, port_str) = host_port.split_once(':').unwrap_or((host_port, ""));
    let port: u16 = port_str.parse().unwrap_or(if use_tls { 443 } else { 80 });
    Ok((host.to_string(), port, format!("/{}", path), use_tls))
}

fn generate_ws_key() -> String {
    let mut bytes = [0u8; 16];
    std::fs::File::open("/dev/urandom").and_then(|mut f| std::io::Read::read_exact(&mut f, &mut bytes)).ok();
    base64::engine::general_purpose::STANDARD.encode(&bytes)
}

// ── Dispatch ──

pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "connect" => Some(ws_connect(args)),
        _ => None,
    }
}

pub fn dispatch_method(object: &Value, method: &str, args: Vec<Value>) -> Option<StdlibResult> {
    if !matches!(object, Value::Struct { name, .. } if name == "WebSocket") {
        return None;
    }
    match method {
        "recv" => Some(ws_recv(object, args)),
        "recv_all" => Some(ws_recv_all(object, args)),
        "send" => Some(ws_send(object, args)),
        "close" => Some(ws_close(object)),
        _ => None,
    }
}

pub fn is_known_function(function: &str) -> bool {
    matches!(function, "connect")
}

fn ws_connect(args: Vec<Value>) -> StdlibResult {
    let url = expect_first_str(&args, "url")?;
    let ws = WebSocket::connect(url)?;
    Ok(Value::Struct {
        name: "WebSocket".into(),
        fields: vec![("url".into(), Value::String(ws.url.clone()))],
    })
}

fn ws_recv(value: &Value, args: Vec<Value>) -> StdlibResult {
    let fields = match value {
        Value::Struct { name, fields } if name == "WebSocket" => fields,
        _ => return Err(format!("Expected WebSocket, got {}", type_name(value))),
    };
    // We need mutable access — recreate from URL for now
    let url = field_str(fields, "url");
    let mut ws = WebSocket::connect(&url)?;
    let timeout = args.first().and_then(|v| if let Value::Int(i) = v { Some(*i as u64) } else { None }).unwrap_or(5000);
    match ws.recv_timeout(timeout)? {
        Some(msg) => Ok(Value::String(msg)),
        None => Ok(Value::Nil),
    }
}

fn ws_recv_all(value: &Value, args: Vec<Value>) -> StdlibResult {
    let fields = match value {
        Value::Struct { name, fields } if name == "WebSocket" => fields,
        _ => return Err(format!("Expected WebSocket, got {}", type_name(value))),
    };
    let url = field_str(fields, "url");
    let mut ws = WebSocket::connect(&url)?;
    let limit = args.first().and_then(|v| if let Value::Int(i) = v { Some(*i as usize) } else { None }).unwrap_or(100);
    let msgs = ws.recv_all(limit)?;
    Ok(Value::Array(msgs.into_iter().map(Value::String).collect()))
}

fn ws_send(value: &Value, args: Vec<Value>) -> StdlibResult {
    let fields = match value {
        Value::Struct { name, fields } if name == "WebSocket" => fields,
        _ => return Err(format!("Expected WebSocket, got {}", type_name(value))),
    };
    let url = field_str(fields, "url");
    let mut ws = WebSocket::connect(&url)?;
    let text = expect_first_str(&args, "text")?;
    ws.send_text(text)?;
    Ok(Value::Nil)
}

fn ws_close(value: &Value) -> StdlibResult {
    let fields = match value {
        Value::Struct { name, fields } if name == "WebSocket" => fields,
        _ => return Err(format!("Expected WebSocket, got {}", type_name(value))),
    };
    let url = field_str(fields, "url");
    let mut ws = WebSocket::connect(&url)?;
    // Send close frame
    let _ = ws.stream.write_all(&[0x88, 0x00]);
    Ok(Value::Nil)
}

fn field_str(fields: &[(String, Value)], name: &str) -> String {
    fields.iter().find(|(n,_)| n == name)
        .and_then(|(_, v)| if let Value::String(s) = v { Some(s.clone()) } else { None })
        .unwrap_or_default()
}

fn expect_first_str<'a>(args: &'a [Value], name: &str) -> Result<&'a String, String> {
    match args.first() {
        Some(Value::String(s)) => Ok(s),
        Some(o) => Err(format!("Expected String {name}, got {}", type_name(o))),
        None => Err(format!("Missing {name} argument")),
    }
}
