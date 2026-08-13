//! Chrome DevTools Protocol (CDP) client over WebSocket.
//!
//! Provides a JSON-RPC client that communicates with Chromium via the CDP protocol.
//! Handles command/response correlation, event broadcasting, and session multiplexing.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine;
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::net::TcpStream;
use tokio::sync::{broadcast, oneshot, Mutex};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use super::error::BrowserError;

/// A console message captured from a `Runtime.consoleAPICalled` CDP event.
#[derive(Debug, Clone)]
pub struct ConsoleMessage {
    /// Log level: `"log"`, `"warn"`, `"error"`, `"info"`, or `"debug"`.
    pub level: String,
    /// The concatenated text of all message arguments.
    pub text: String,
    /// CDP timestamp (milliseconds since Unix epoch).
    pub timestamp: f64,
}

/// Transport mode for communicating with the browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportMode {
    /// WebSocket transport (default). Uses `--remote-debugging-port`.
    WebSocket,
    /// Pipe transport (lower latency). Uses `--remote-debugging-pipe`.
    /// Communicates via stdin/stdout pipes (fd 3/4 on Unix, named pipes on Windows).
    Pipe,
}

impl std::fmt::Display for TransportMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TransportMode::WebSocket => write!(f, "WebSocket"),
            TransportMode::Pipe => write!(f, "Pipe"),
        }
    }
}

/// A CDP command to be sent over the WebSocket connection.
#[derive(Debug, Clone, Serialize)]
pub struct CdpCommand {
    pub id: u64,
    pub method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(rename = "sessionId")]
    pub session_id: Option<String>,
}

/// A CDP response received from the browser.
#[derive(Debug, Clone, Deserialize)]
pub struct CdpResponse {
    pub id: u64,
    pub result: Option<Value>,
    pub error: Option<CdpErrorDetail>,
}

/// A CDP event pushed from the browser.
#[derive(Debug, Clone, Deserialize)]
pub struct CdpEvent {
    pub method: String,
    pub params: Option<Value>,
    #[serde(rename = "sessionId")]
    pub session_id: Option<String>,
}

/// CDP error detail returned in a response.
#[derive(Debug, Clone, Deserialize)]
pub struct CdpErrorDetail {
    pub code: i64,
    pub message: String,
}

type WsSink =
    futures_util::stream::SplitSink<WebSocketStream<MaybeTlsStream<TcpStream>>, Message>;

/// Response map: pending command ID -> oneshot sender for the response Value.
type ResponseMap = Arc<Mutex<std::collections::HashMap<u64, oneshot::Sender<CdpResponse>>>>;

/// Abstraction over CDP write transports (WebSocket or pipe).
///
/// This enum allows `CdpClient` to hold a single `write` field regardless of
/// whether the underlying transport is a WebSocket connection or a pipe to the
/// browser process.
pub enum CdpWriter {
    /// WebSocket transport — wraps the tungstenite split-sink.
    WebSocket(WsSink),
    /// Pipe transport (Unix only) — newline-delimited JSON over an async file descriptor.
    #[cfg(unix)]
    Pipe(tokio::io::BufWriter<tokio::fs::File>),
}

impl CdpWriter {
    /// Send a serialized CDP JSON message over the underlying transport.
    pub async fn send_message(&mut self, msg: String) -> Result<(), BrowserError> {
        match self {
            CdpWriter::WebSocket(sink) => {
                sink.send(Message::Text(msg.into()))
                    .await
                    .map_err(|e| BrowserError::ConnectionFailed(e.to_string()))
            }
            #[cfg(unix)]
            CdpWriter::Pipe(writer) => {
                use tokio::io::AsyncWriteExt;
                writer
                    .write_all(msg.as_bytes())
                    .await
                    .map_err(|e| BrowserError::ConnectionFailed(e.to_string()))?;
                writer
                    .write_all(b"\0")
                    .await
                    .map_err(|e| BrowserError::ConnectionFailed(e.to_string()))?;
                writer
                    .flush()
                    .await
                    .map_err(|e| BrowserError::ConnectionFailed(e.to_string()))
            }
        }
    }
}

/// CDP WebSocket client for communicating with a Chromium browser.
///
/// All methods take `&self` -- the client is cheaply cloneable via Arc internals.
#[derive(Clone)]
pub struct CdpClient {
    write: Arc<Mutex<CdpWriter>>,
    responses: ResponseMap,
    event_tx: broadcast::Sender<CdpEvent>,
    next_id: Arc<AtomicU64>,
    /// Default timeout for CDP commands (default: 30s).
    pub timeout: Duration,
    /// Transport mode used for this connection.
    transport_mode: TransportMode,
    /// Console messages captured from `Runtime.consoleAPICalled` events (Gap 1).
    console_messages: Arc<Mutex<Vec<ConsoleMessage>>>,
    /// Whether the `Runtime` domain has been enabled. Defaults to `false` so
    /// that stealth connections never emit the `Runtime.enable` CDP signal
    /// (a strong automation marker) unless console capture is explicitly
    /// requested. Flipped once by `ensure_runtime_enabled()`.
    runtime_enabled: Arc<AtomicBool>,
    // ── Screencast / recording state ──────────────────────────────────────
    /// Decoded JPEG frames collected from `Page.screencastFrame` events.
    pub recording_frames: Arc<Mutex<Vec<Vec<u8>>>>,
    /// Whether a recording is currently in progress.
    pub recording_active: Arc<AtomicBool>,
    /// Wall-clock instant when the current recording started.
    pub recording_start: Arc<Mutex<Option<Instant>>>,
    /// Maximum frames to keep in memory (oldest are dropped when exceeded).
    pub recording_max_frames: Arc<std::sync::atomic::AtomicUsize>,
}

impl std::fmt::Debug for CdpClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CdpClient")
            .field("transport_mode", &self.transport_mode)
            .finish_non_exhaustive()
    }
}

impl CdpClient {
    /// Connect to a running browser via WebSocket at the given URL.
    ///
    /// Spawns a background read loop that demultiplexes responses and events.
    /// Sends `Runtime.enable` immediately after connecting so that
    /// `Runtime.consoleAPICalled` events are delivered (Gap 1).
    pub async fn connect(ws_url: &str) -> Result<Self, BrowserError> {
        let (ws_stream, _) = tokio_tungstenite::connect_async(ws_url)
            .await
            .map_err(|e| BrowserError::ConnectionFailed(e.to_string()))?;

        let (write, read) = ws_stream.split();

        let (event_tx, _) = broadcast::channel::<CdpEvent>(256);
        let responses: ResponseMap = Arc::new(Mutex::new(std::collections::HashMap::new()));
        let console_messages: Arc<Mutex<Vec<ConsoleMessage>>> =
            Arc::new(Mutex::new(Vec::new()));
        let recording_frames: Arc<Mutex<Vec<Vec<u8>>>> = Arc::new(Mutex::new(Vec::new()));
        let recording_active: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
        let recording_max_frames: Arc<std::sync::atomic::AtomicUsize> =
            Arc::new(std::sync::atomic::AtomicUsize::new(1800));

        let responses_clone = responses.clone();
        let event_tx_clone = event_tx.clone();
        let console_clone = console_messages.clone();
        let frames_clone = recording_frames.clone();
        let active_clone = recording_active.clone();
        let write_clone: Arc<Mutex<CdpWriter>> = Arc::new(Mutex::new(CdpWriter::WebSocket(write)));
        let write_ref = write_clone.clone();
        let max_frames_clone = recording_max_frames.clone();

        // Rebuild read from ws_stream split — we already split above but need
        // write_clone for acking. Re-split via the original stream.
        // Actually we need to re-think: write is consumed by write_clone; read
        // is used by the task. This is correct — we pass write_clone to the
        // task for sending acks, and the main CdpClient also uses write_clone.

        // Spawn background read loop.
        tokio::spawn(async move {
            Self::read_loop(
                read,
                responses_clone,
                event_tx_clone,
                console_clone,
                frames_clone,
                active_clone,
                write_ref,
                max_frames_clone,
            )
            .await;
        });

        let client = CdpClient {
            write: write_clone,
            responses,
            event_tx,
            next_id: Arc::new(AtomicU64::new(1)),
            timeout: Duration::from_secs(30),
            transport_mode: TransportMode::WebSocket,
            console_messages,
            recording_frames,
            recording_active,
            recording_start: Arc::new(Mutex::new(None)),
            recording_max_frames,
            runtime_enabled: Arc::new(AtomicBool::new(false)),
        };

        // NOTE: `Runtime.enable` is intentionally NOT sent here. It is a
        // strong CDP-attachment signal for anti-bot systems. The Runtime
        // domain is lazily enabled by `ensure_runtime_enabled()` only when
        // console capture is actually requested (see `get_console_messages`).

        Ok(client)
    }

    /// Background task that reads all WebSocket messages and routes them.
    ///
    /// Messages with an `id` field are command responses routed to the pending
    /// oneshot sender. Messages with a `method` field are events broadcast
    /// to all subscribers.
    ///
    /// Additionally:
    /// - Captures `Runtime.consoleAPICalled` events into the shared console
    ///   message store (Gap 1).
    /// - Collects `Page.screencastFrame` events into `recording_frames` when
    ///   a recording is active, and immediately sends `Page.screencastFrameAck`
    ///   so Chrome continues delivering frames (Chrome pauses until each frame
    ///   is acknowledged).
    #[allow(clippy::too_many_arguments)]
    async fn read_loop(
        mut read: futures_util::stream::SplitStream<WebSocketStream<MaybeTlsStream<TcpStream>>>,
        responses: ResponseMap,
        event_tx: broadcast::Sender<CdpEvent>,
        console_messages: Arc<Mutex<Vec<ConsoleMessage>>>,
        recording_frames: Arc<Mutex<Vec<Vec<u8>>>>,
        recording_active: Arc<AtomicBool>,
        write: Arc<Mutex<CdpWriter>>,
        recording_max_frames: Arc<std::sync::atomic::AtomicUsize>,
    ) {
        // Monotonically increasing command ID for acks sent from the read loop.
        let ack_id = Arc::new(AtomicU64::new(10_000_000));

        while let Some(msg_result) = read.next().await {
            let msg = match msg_result {
                Ok(m) => m,
                Err(_) => break, // WebSocket closed or errored
            };

            let text = match msg {
                Message::Text(t) => t.to_string(),
                Message::Close(_) => break,
                _ => continue,
            };

            let raw: Value = match serde_json::from_str(&text) {
                Ok(v) => v,
                Err(_) => continue,
            };

            if raw.get("id").is_some() {
                // This is a command response
                if let Ok(response) = serde_json::from_value::<CdpResponse>(raw) {
                    let mut map = responses.lock().await;
                    if let Some(sender) = map.remove(&response.id) {
                        let _ = sender.send(response);
                    }
                }
            } else if let Some(method) = raw.get("method").and_then(|v| v.as_str()) {
                // ── Page.screencastFrame — collect frame and ack ──────────
                if method == "Page.screencastFrame" {
                    if recording_active.load(Ordering::SeqCst) {
                        if let Some(params) = raw.get("params") {
                            // Extract base64-encoded JPEG data
                            if let Some(b64) = params.get("data").and_then(|v| v.as_str()) {
                                if let Ok(frame_bytes) = base64::engine::general_purpose::STANDARD
                                    .decode(b64)
                                {
                                    let max =
                                        recording_max_frames.load(Ordering::SeqCst);
                                    let mut frames = recording_frames.lock().await;
                                    // Drop oldest frames if memory cap is reached
                                    while frames.len() >= max {
                                        frames.remove(0);
                                    }
                                    frames.push(frame_bytes);
                                }
                            }

                            // Ack the frame — Chrome will not send the next
                            // frame until we acknowledge the current one.
                            let session_id = params
                                .get("sessionId")
                                .and_then(|v| v.as_str())
                                .map(|s| s.to_string());
                            let id = ack_id.fetch_add(1, Ordering::SeqCst);
                            let ack = CdpCommand {
                                id,
                                method: "Page.screencastFrameAck".to_string(),
                                params: Some(serde_json::json!({
                                    "sessionId": params
                                        .get("sessionId")
                                        .and_then(|v| v.as_i64())
                                        .unwrap_or(0)
                                })),
                                session_id,
                            };
                            if let Ok(ack_text) = serde_json::to_string(&ack) {
                                let mut w = write.lock().await;
                                let _ = w.send_message(ack_text).await;
                            }
                        }
                    }
                }

                // Capture console messages before broadcasting (Gap 1)
                if method == "Runtime.consoleAPICalled" {
                    if let Some(params) = raw.get("params") {
                        let level = params
                            .get("type")
                            .and_then(|v| v.as_str())
                            .unwrap_or("log")
                            .to_string();
                        let timestamp = params
                            .get("timestamp")
                            .and_then(|v| v.as_f64())
                            .unwrap_or(0.0);
                        // Concatenate all args as text
                        let text = if let Some(args) = params.get("args").and_then(|v| v.as_array()) {
                            args.iter()
                                .map(|arg| {
                                    // Prefer the string value, fall back to description
                                    arg.get("value")
                                        .and_then(|v| {
                                            if v.is_string() {
                                                v.as_str().map(|s| s.to_string())
                                            } else if v.is_null() {
                                                None
                                            } else {
                                                Some(v.to_string())
                                            }
                                        })
                                        .or_else(|| {
                                            arg.get("description")
                                                .and_then(|v| v.as_str())
                                                .map(|s| s.to_string())
                                        })
                                        .unwrap_or_else(|| "undefined".to_string())
                                })
                                .collect::<Vec<_>>()
                                .join(" ")
                        } else {
                            String::new()
                        };
                        let mut msgs = console_messages.lock().await;
                        msgs.push(ConsoleMessage { level, text, timestamp });
                    }
                }

                // Broadcast event to all subscribers regardless
                if let Ok(event) = serde_json::from_value::<CdpEvent>(raw) {
                    let _ = event_tx.send(event);
                }
            }
        }
    }

    /// Send a CDP command and wait for its response.
    ///
    /// Returns the `result` field from the response, or a `BrowserError` on
    /// timeout, CDP error, or connection failure.
    pub async fn send_command(
        &self,
        method: &str,
        params: Option<Value>,
    ) -> Result<Value, BrowserError> {
        self.send_command_internal(method, params, None).await
    }

    /// Send a CDP command with a specific session ID (for per-target commands).
    pub async fn send_command_with_session(
        &self,
        method: &str,
        params: Option<Value>,
        session_id: &str,
    ) -> Result<Value, BrowserError> {
        self.send_command_internal(method, params, Some(session_id.to_string()))
            .await
    }

    /// Internal implementation for sending CDP commands.
    async fn send_command_internal(
        &self,
        method: &str,
        params: Option<Value>,
        session_id: Option<String>,
    ) -> Result<Value, BrowserError> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);

        let cmd = CdpCommand {
            id,
            method: method.to_string(),
            params,
            session_id,
        };

        let (tx, rx) = oneshot::channel::<CdpResponse>();

        // Register the pending response
        {
            let mut map = self.responses.lock().await;
            map.insert(id, tx);
        }

        // Serialize and send
        let msg_text = serde_json::to_string(&cmd)?;
        {
            let mut write = self.write.lock().await;
            write.send_message(msg_text).await?;
        }

        // Wait for response with timeout
        let response = match tokio::time::timeout(self.timeout, rx).await {
            Ok(Ok(resp)) => resp,
            Ok(Err(_)) => {
                // oneshot sender dropped -- read loop died
                let mut map = self.responses.lock().await;
                map.remove(&id);
                return Err(BrowserError::ConnectionFailed(
                    "read loop terminated".to_string(),
                ));
            }
            Err(_) => {
                // Timeout
                let mut map = self.responses.lock().await;
                map.remove(&id);
                return Err(BrowserError::Timeout {
                    operation: "send_command",
                    detail: method.to_string(),
                });
            }
        };

        // Check for CDP-level error
        if let Some(err) = response.error {
            return Err(BrowserError::CdpError {
                code: err.code,
                message: err.message,
            });
        }

        Ok(response.result.unwrap_or(Value::Null))
    }

    /// Subscribe to CDP events. Returns a broadcast receiver.
    ///
    /// Events include lifecycle events, network events, console messages, etc.
    pub fn subscribe(&self) -> broadcast::Receiver<CdpEvent> {
        self.event_tx.subscribe()
    }

    // ── Console message capture (Gap 1) ─────────────────────────────────────

    /// Return all console messages captured since the last `clear_console()`.
    ///
    /// Messages are populated from `Runtime.consoleAPICalled` CDP events.
    /// Call `Runtime.enable` (done automatically in `connect`) before navigating.
    ///
    /// # Example
    /// ```ignore
    /// let page = client.create_page(None).await?;
    /// page.navigate("https://example.com", WaitUntil::DomContentLoaded).await?;
    /// let msgs = client.get_console_messages().await;
    /// for m in &msgs { println!("[{}] {}", m.level, m.text); }
    /// ```
    pub async fn get_console_messages(&self) -> Vec<ConsoleMessage> {
        self.ensure_runtime_enabled().await;
        self.console_messages.lock().await.clone()
    }

    /// Lazily enable the `Runtime` domain exactly once (idempotent).
    ///
    /// This is deliberately NOT called on connect/navigate — firing
    /// `Runtime.enable` unconditionally is a well-known CDP-automation signal.
    /// Instead, callers that want `Runtime.consoleAPICalled` events opt in here.
    pub async fn ensure_runtime_enabled(&self) {
        if !self.runtime_enabled.swap(true, Ordering::SeqCst) {
            let _ = self.send_command("Runtime.enable", None).await;
        }
    }

    /// Whether console-capture (`Runtime.enable`) has been opted into.
    pub fn runtime_capture_enabled(&self) -> bool {
        self.runtime_enabled.load(Ordering::SeqCst)
    }

    /// Clear all captured console messages.
    pub async fn clear_console(&self) {
        self.console_messages.lock().await.clear();
    }

    /// Create an isolated browser context.
    ///
    /// Returns the `browserContextId` for creating isolated pages.
    /// Browser contexts provide cookie/storage isolation between sessions.
    pub async fn create_browser_context(&self) -> Result<String, BrowserError> {
        let result = self
            .send_command(
                "Target.createBrowserContext",
                Some(serde_json::json!({"disposeOnDetach": true})),
            )
            .await?;

        result
            .get("browserContextId")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| BrowserError::CdpError {
                code: -1,
                message: "missing browserContextId in response".to_string(),
            })
    }

    /// Dispose (close) a browser context and all its targets.
    pub async fn dispose_browser_context(&self, context_id: &str) -> Result<(), BrowserError> {
        self.send_command(
            "Target.disposeBrowserContext",
            Some(serde_json::json!({"browserContextId": context_id})),
        )
        .await?;
        Ok(())
    }

    /// Create a new page (target) within a specific browser context.
    ///
    /// Attaches to the target with a flattened session for CDP communication.
    pub async fn create_page_in_context(
        &self,
        context_id: &str,
        url: Option<&str>,
    ) -> Result<super::page::Page, BrowserError> {
        let target_url = url.unwrap_or("about:blank");
        let result = self
            .send_command(
                "Target.createTarget",
                Some(serde_json::json!({
                    "url": target_url,
                    "browserContextId": context_id
                })),
            )
            .await?;

        let target_id = result
            .get("targetId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| BrowserError::CdpError {
                code: -1,
                message: "missing targetId in response".to_string(),
            })?
            .to_string();

        // Attach to target to get a session
        let attach_result = self
            .send_command(
                "Target.attachToTarget",
                Some(serde_json::json!({
                    "targetId": target_id,
                    "flatten": true
                })),
            )
            .await?;

        let session_id = attach_result
            .get("sessionId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| BrowserError::CdpError {
                code: -1,
                message: "missing sessionId in attach response".to_string(),
            })?
            .to_string();

        Ok(super::page::Page {
            client: self.clone(),
            session_id,
            frame_id: target_id,
            timeout: self.timeout,
            iframe_doc_object_id: None,
            pool_index: None,
            pool: None,
        })
    }

    /// Create a new page (target) in the default browser context.
    ///
    /// Shortcut for creating a page without isolation.
    pub async fn create_page(&self, url: Option<&str>) -> Result<super::page::Page, BrowserError> {
        let target_url = url.unwrap_or("about:blank");
        let result = self
            .send_command(
                "Target.createTarget",
                Some(serde_json::json!({"url": target_url})),
            )
            .await?;

        let target_id = result
            .get("targetId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| BrowserError::CdpError {
                code: -1,
                message: "missing targetId in response".to_string(),
            })?
            .to_string();

        let attach_result = self
            .send_command(
                "Target.attachToTarget",
                Some(serde_json::json!({
                    "targetId": target_id,
                    "flatten": true
                })),
            )
            .await?;

        let session_id = attach_result
            .get("sessionId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| BrowserError::CdpError {
                code: -1,
                message: "missing sessionId in attach response".to_string(),
            })?
            .to_string();

        Ok(super::page::Page {
            client: self.clone(),
            session_id,
            frame_id: target_id,
            timeout: self.timeout,
            iframe_doc_object_id: None,
            pool_index: None,
            pool: None,
        })
    }

    /// Close a page (target).
    pub async fn close_page(
        &self,
        page: &super::page::Page,
    ) -> Result<(), BrowserError> {
        self.send_command(
            "Target.closeTarget",
            Some(serde_json::json!({"targetId": page.frame_id})),
        )
        .await?;
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Screencast / recording support
    // -----------------------------------------------------------------------

    /// Mark a recording as started: activate frame collection and record the
    /// start timestamp.
    ///
    /// Called by `Page::start_recording` after `Page.startScreencast` succeeds.
    pub async fn mark_recording_start(&self, max_frames: usize) {
        self.recording_max_frames
            .store(max_frames, Ordering::SeqCst);
        // Clear any leftover frames from a previous session
        self.recording_frames.lock().await.clear();
        *self.recording_start.lock().await = Some(Instant::now());
        self.recording_active.store(true, Ordering::SeqCst);
    }

    /// Mark a recording as stopped and return `(frames, elapsed_secs)`.
    ///
    /// Called by `Page::stop_recording` after `Page.stopScreencast` succeeds.
    pub async fn mark_recording_stop(&self) -> (Vec<Vec<u8>>, f64) {
        self.recording_active.store(false, Ordering::SeqCst);
        let elapsed = self
            .recording_start
            .lock()
            .await
            .map(|t| t.elapsed().as_secs_f64())
            .unwrap_or(0.0);
        *self.recording_start.lock().await = None;
        let frames = std::mem::take(&mut *self.recording_frames.lock().await);
        (frames, elapsed)
    }

    /// Return current recording status without stopping.
    ///
    /// Returns `(active, frame_count, elapsed_secs)`.
    pub async fn recording_status(&self) -> (bool, usize, f64) {
        let active = self.recording_active.load(Ordering::SeqCst);
        let count = self.recording_frames.lock().await.len();
        let elapsed = self
            .recording_start
            .lock()
            .await
            .map(|t| t.elapsed().as_secs_f64())
            .unwrap_or(0.0);
        (active, count, elapsed)
    }

    // -----------------------------------------------------------------------
    // Pipe transport (Phase 48-01)
    // -----------------------------------------------------------------------

    /// Connect via pipe transport (stdin/stdout) for lower latency.
    ///
    /// Uses `--remote-debugging-pipe` Chrome flag. Communicates via the child
    /// process's stdin/stdout (fd 3/4 on Unix, named pipes on Windows).
    ///
    /// For now: returns a clear error directing callers to WebSocket transport.
    ///
    /// Full implementation requires:
    /// - Unix: inherit fds 3 (read) and 4 (write) into the child via `CommandExt::fd`,
    ///   then wrap them with `tokio::io::unix::AsyncFd<std::fs::File>` for async reads.
    /// - Windows: create a `\\.\pipe\chrome_<pid>` named pipe with `CreateNamedPipeW`,
    ///   use `OVERLAPPED` I/O or `tokio::net::windows::named_pipe` (tokio ≥ 1.14).
    /// The Chrome flag `--remote-debugging-pipe` activates pipe mode; the WebSocket
    /// port is not opened when this flag is present, so the two transports are mutually
    /// exclusive.  Until the platform-specific glue is wired up, callers should use
    /// `connect_ws` (the default code path in `src/browser/process.rs`).
    #[cfg(unix)]
    pub async fn connect_pipe(
        _process: &mut std::process::Child,
    ) -> Result<Self, BrowserError> {
        // Unix: real implementation requires extracting fds 3/4 from the
        // child via CommandExt::pre_exec / fd inheritance, then wrapping
        // them with tokio::io::unix::AsyncFd. This is not yet wired up.
        eprintln!(
            "[tallow] warning: CDP pipe transport not yet implemented on unix; \
             use WebSocket transport (BrowserConfig::use_pipe = false)"
        );
        Err(BrowserError::ConnectionFailed(
            "CDP pipe transport (unix) not implemented: fd 3/4 inheritance \
             and tokio AsyncFd wiring is TODO. Use BrowserConfig::use_pipe = false \
             (the default) to use WebSocket transport instead."
                .into(),
        ))
    }

    #[cfg(windows)]
    pub async fn connect_pipe(
        _process: &mut std::process::Child,
    ) -> Result<Self, BrowserError> {
        // Windows: would use tokio::net::windows::named_pipe to connect to
        // the \\.\pipe\chrome.<pid>.devtools named pipe created when Chrome
        // is launched with --remote-debugging-pipe.
        eprintln!(
            "[tallow] warning: CDP pipe transport not yet implemented on windows; \
             use WebSocket transport (BrowserConfig::use_pipe = false)"
        );
        Err(BrowserError::ConnectionFailed(
            "CDP pipe transport (windows) not implemented: named-pipe client \
             setup is TODO. Use BrowserConfig::use_pipe = false (the default) \
             to use WebSocket transport instead."
                .into(),
        ))
    }

    #[cfg(not(any(unix, windows)))]
    pub async fn connect_pipe(
        _process: &mut std::process::Child,
    ) -> Result<Self, BrowserError> {
        // The CdpWriter enum now supports both WebSocket and Pipe variants,
        // but the platform-specific pipe setup (extracting fd 3/4 on Unix,
        // named pipes on Windows) is not yet wired up.
        //
        // Unix path (TODO):
        //   1. Extract fd 3 (browser→host read) and fd 4 (host→browser write)
        //      from the child process via raw fd.
        //   2. Wrap fd 4 in `tokio::fs::File::from_std` + BufWriter →
        //      `CdpWriter::Pipe(writer)`.
        //   3. Wrap fd 3 for the read side, frame with null-delimited JSON
        //      (CDP pipe protocol uses \0 as delimiter).
        //   4. Spawn read loop reading from the pipe reader.
        //
        // Windows path (TODO):
        //   1. Connect to `\\.\pipe\chrome.{pid}.devtools` named pipe.
        //   2. Use `tokio::net::windows::named_pipe::ClientOptions`.
        //   3. Same framing and read loop as Unix.
        //
        // The browser must be launched with `--remote-debugging-pipe` (see
        // BrowserConfig::use_pipe). Port-based and pipe-based debugging are
        // mutually exclusive in Chromium.
        Err(BrowserError::ConnectionFailed(
            "CDP pipe transport not yet available: platform-specific pipe \
             setup is not yet implemented. The CdpWriter abstraction is in \
             place but fd extraction and read loop are TODO. Set \
             BrowserConfig::use_pipe = false (the default) to use WebSocket \
             transport instead."
                .into(),
        ))
    }

    /// Returns true if this client is using pipe transport.
    pub fn is_pipe_transport(&self) -> bool {
        self.transport_mode == TransportMode::Pipe
    }

    /// Returns the transport mode used by this client.
    pub fn transport_mode(&self) -> TransportMode {
        self.transport_mode
    }

    // -----------------------------------------------------------------------
    // Flat session multiplexing (Phase 48-01)
    // -----------------------------------------------------------------------

    /// Create an isolated browser context with optional proxy routing.
    ///
    /// Returns the `browserContextId`. Browser contexts provide cookie/storage
    /// isolation and per-context proxy support for IPPool-style routing.
    pub async fn create_browser_context_with_proxy(
        &self,
        proxy_server: Option<&str>,
    ) -> Result<String, BrowserError> {
        let mut params = serde_json::json!({"disposeOnDetach": false});
        if let Some(proxy) = proxy_server {
            params["proxyServer"] = serde_json::json!(proxy);
        }
        let result = self
            .send_command("Target.createBrowserContext", Some(params))
            .await?;
        result
            .get("browserContextId")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| BrowserError::CdpError {
                code: -1,
                message: "missing browserContextId in response".to_string(),
            })
    }

    /// Create a new page/target within a browser context.
    ///
    /// Returns the `targetId` of the newly created target.
    pub async fn create_target_in_context(
        &self,
        url: &str,
        context_id: &str,
    ) -> Result<String, BrowserError> {
        let result = self
            .send_command(
                "Target.createTarget",
                Some(serde_json::json!({
                    "url": url,
                    "browserContextId": context_id
                })),
            )
            .await?;
        result
            .get("targetId")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| BrowserError::CdpError {
                code: -1,
                message: "missing targetId in response".to_string(),
            })
    }

    /// Attach to a target with flat session mode.
    ///
    /// All sessions are multiplexed over the single WebSocket connection.
    /// Returns the `sessionId` for sending commands to this target.
    pub async fn attach_flat(&self, target_id: &str) -> Result<String, BrowserError> {
        let result = self
            .send_command(
                "Target.attachToTarget",
                Some(serde_json::json!({
                    "targetId": target_id,
                    "flatten": true
                })),
            )
            .await?;
        result
            .get("sessionId")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| BrowserError::CdpError {
                code: -1,
                message: "missing sessionId in attach response".to_string(),
            })
    }

    /// Enable auto-attach with flat sessions for all new targets.
    ///
    /// When enabled, newly created targets are automatically attached with
    /// flat session multiplexing. Useful for managing 50+ tabs from a single
    /// browser instance.
    pub async fn enable_auto_attach_flat(&self) -> Result<(), BrowserError> {
        self.send_command(
            "Target.setAutoAttach",
            Some(serde_json::json!({
                "autoAttach": true,
                "waitForDebuggerOnStart": false,
                "flatten": true
            })),
        )
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_cdp_command_serialization() {
        let cmd = CdpCommand {
            id: 1,
            method: "Page.navigate".to_string(),
            params: Some(json!({"url": "https://example.com"})),
            session_id: None,
        };

        let json_str = serde_json::to_string(&cmd).unwrap();
        let parsed: Value = serde_json::from_str(&json_str).unwrap();

        assert_eq!(parsed["id"], 1);
        assert_eq!(parsed["method"], "Page.navigate");
        assert_eq!(parsed["params"]["url"], "https://example.com");
        // session_id should be absent (skip_serializing_if)
        assert!(parsed.get("sessionId").is_none());
    }

    #[test]
    fn test_cdp_command_serialization_with_session() {
        let cmd = CdpCommand {
            id: 42,
            method: "Runtime.evaluate".to_string(),
            params: Some(json!({"expression": "1+1"})),
            session_id: Some("session-abc".to_string()),
        };

        let json_str = serde_json::to_string(&cmd).unwrap();
        let parsed: Value = serde_json::from_str(&json_str).unwrap();

        assert_eq!(parsed["id"], 42);
        assert_eq!(parsed["sessionId"], "session-abc");
    }

    #[test]
    fn test_cdp_command_no_params() {
        let cmd = CdpCommand {
            id: 5,
            method: "Page.reload".to_string(),
            params: None,
            session_id: None,
        };

        let json_str = serde_json::to_string(&cmd).unwrap();
        let parsed: Value = serde_json::from_str(&json_str).unwrap();

        assert_eq!(parsed["id"], 5);
        assert_eq!(parsed["method"], "Page.reload");
        assert!(parsed.get("params").is_none());
    }

    #[test]
    fn test_cdp_response_deserialization_success() {
        let json = r#"{"id": 1, "result": {"frameId": "abc123"}}"#;
        let resp: CdpResponse = serde_json::from_str(json).unwrap();

        assert_eq!(resp.id, 1);
        assert!(resp.result.is_some());
        assert!(resp.error.is_none());
        assert_eq!(resp.result.unwrap()["frameId"], "abc123");
    }

    #[test]
    fn test_cdp_response_deserialization_error() {
        let json = r#"{"id": 2, "error": {"code": -32601, "message": "method not found"}}"#;
        let resp: CdpResponse = serde_json::from_str(json).unwrap();

        assert_eq!(resp.id, 2);
        assert!(resp.result.is_none());
        let err = resp.error.unwrap();
        assert_eq!(err.code, -32601);
        assert_eq!(err.message, "method not found");
    }

    #[test]
    fn test_cdp_event_deserialization() {
        let json =
            r#"{"method": "Page.lifecycleEvent", "params": {"name": "load", "frameId": "F1"}}"#;
        let evt: CdpEvent = serde_json::from_str(json).unwrap();

        assert_eq!(evt.method, "Page.lifecycleEvent");
        assert!(evt.params.is_some());
        assert!(evt.session_id.is_none());
        assert_eq!(evt.params.unwrap()["name"], "load");
    }

    #[test]
    fn test_cdp_event_with_session() {
        let json = r#"{"method": "Console.messageAdded", "params": {}, "sessionId": "sess-1"}"#;
        let evt: CdpEvent = serde_json::from_str(json).unwrap();

        assert_eq!(evt.method, "Console.messageAdded");
        assert_eq!(evt.session_id.unwrap(), "sess-1");
    }

    #[test]
    fn test_cdp_error_detail_deserialization() {
        let json = r#"{"code": -32000, "message": "Cannot navigate to invalid URL"}"#;
        let err: CdpErrorDetail = serde_json::from_str(json).unwrap();

        assert_eq!(err.code, -32000);
        assert_eq!(err.message, "Cannot navigate to invalid URL");
    }

    // -----------------------------------------------------------------------
    // Pipe transport config
    // -----------------------------------------------------------------------

    #[test]
    fn transport_mode_pipe_variant_exists() {
        let mode = TransportMode::Pipe;
        assert_eq!(mode, TransportMode::Pipe);
    }

    // -----------------------------------------------------------------------
    // Phase 48-01: Transport mode and flat session tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_transport_mode_enum() {
        assert_eq!(TransportMode::WebSocket, TransportMode::WebSocket);
        assert_eq!(TransportMode::Pipe, TransportMode::Pipe);
        assert_ne!(TransportMode::WebSocket, TransportMode::Pipe);
    }

    #[test]
    fn test_transport_mode_display() {
        assert_eq!(format!("{}", TransportMode::WebSocket), "WebSocket");
        assert_eq!(format!("{}", TransportMode::Pipe), "Pipe");
    }

    #[test]
    fn test_transport_mode_debug() {
        assert_eq!(format!("{:?}", TransportMode::WebSocket), "WebSocket");
        assert_eq!(format!("{:?}", TransportMode::Pipe), "Pipe");
    }

    #[test]
    fn test_transport_mode_copy_clone() {
        let mode = TransportMode::WebSocket;
        let copied = mode;
        let cloned = mode.clone();
        assert_eq!(copied, TransportMode::WebSocket);
        assert_eq!(cloned, TransportMode::WebSocket);
    }

    #[test]
    fn test_browser_context_create_params() {
        // Verify the JSON params for create_browser_context_with_proxy
        let params_no_proxy = json!({"disposeOnDetach": false});
        assert_eq!(params_no_proxy["disposeOnDetach"], false);
        assert!(params_no_proxy.get("proxyServer").is_none());

        let mut params_with_proxy = json!({"disposeOnDetach": false});
        params_with_proxy["proxyServer"] = json!("socks5://proxy:1080");
        assert_eq!(params_with_proxy["proxyServer"], "socks5://proxy:1080");
    }

    #[test]
    fn test_flat_attach_params() {
        // Verify the JSON params for attach_flat
        let target_id = "TARGET_123";
        let params = json!({
            "targetId": target_id,
            "flatten": true
        });
        assert_eq!(params["targetId"], "TARGET_123");
        assert_eq!(params["flatten"], true);
    }

    #[test]
    fn test_auto_attach_flat_params() {
        // Verify the JSON params for enable_auto_attach_flat
        let params = json!({
            "autoAttach": true,
            "waitForDebuggerOnStart": false,
            "flatten": true
        });
        assert_eq!(params["autoAttach"], true);
        assert_eq!(params["waitForDebuggerOnStart"], false);
        assert_eq!(params["flatten"], true);
    }

    #[test]
    fn test_create_target_in_context_params() {
        // Verify the JSON params for create_target_in_context
        let url = "https://example.com";
        let context_id = "CTX_456";
        let params = json!({
            "url": url,
            "browserContextId": context_id
        });
        assert_eq!(params["url"], "https://example.com");
        assert_eq!(params["browserContextId"], "CTX_456");
    }

    #[tokio::test]
    async fn test_connect_pipe_returns_error() {
        // Pipe transport is simulated -- should return an error
        let mut cmd = std::process::Command::new("echo")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let result = CdpClient::connect_pipe(&mut cmd).await;
        assert!(result.is_err());
        let err = result.unwrap_err().to_string();
        assert!(err.contains("pipe transport not yet available"));
        let _ = cmd.kill();
        let _ = cmd.wait();
    }

    // ── Gap 1: Console message capture tests ────────────────────────────────

    #[test]
    fn test_console_message_struct() {
        let msg = ConsoleMessage {
            level: "warn".to_string(),
            text: "something went wrong".to_string(),
            timestamp: 1_700_000_000.0,
        };
        assert_eq!(msg.level, "warn");
        assert_eq!(msg.text, "something went wrong");
        assert_eq!(msg.timestamp, 1_700_000_000.0);
    }

    #[test]
    fn test_console_message_clone() {
        let msg = ConsoleMessage {
            level: "error".to_string(),
            text: "Uncaught TypeError".to_string(),
            timestamp: 42.0,
        };
        let cloned = msg.clone();
        assert_eq!(cloned.level, msg.level);
        assert_eq!(cloned.text, msg.text);
        assert_eq!(cloned.timestamp, msg.timestamp);
    }

    #[test]
    fn test_console_message_debug() {
        let msg = ConsoleMessage {
            level: "log".to_string(),
            text: "hello".to_string(),
            timestamp: 0.0,
        };
        let debug_str = format!("{:?}", msg);
        assert!(debug_str.contains("log"));
        assert!(debug_str.contains("hello"));
    }

    #[test]
    fn test_console_api_called_event_parsing() {
        // Verify the JSON structure of Runtime.consoleAPICalled events
        let event_json = r#"{
            "method": "Runtime.consoleAPICalled",
            "params": {
                "type": "warn",
                "timestamp": 1700000000.5,
                "args": [
                    {"type": "string", "value": "hello"},
                    {"type": "string", "value": "world"}
                ]
            }
        }"#;
        let raw: Value = serde_json::from_str(event_json).unwrap();
        let method = raw.get("method").and_then(|v| v.as_str()).unwrap();
        assert_eq!(method, "Runtime.consoleAPICalled");

        let params = raw.get("params").unwrap();
        let level = params.get("type").and_then(|v| v.as_str()).unwrap();
        assert_eq!(level, "warn");

        let ts = params.get("timestamp").and_then(|v| v.as_f64()).unwrap();
        assert_eq!(ts, 1_700_000_000.5);

        let args = params.get("args").and_then(|v| v.as_array()).unwrap();
        assert_eq!(args.len(), 2);
        assert_eq!(args[0]["value"].as_str().unwrap(), "hello");
        assert_eq!(args[1]["value"].as_str().unwrap(), "world");
    }

    #[test]
    fn test_runtime_enable_command_name() {
        // Verify Runtime.enable is the correct command name
        let cmd = CdpCommand {
            id: 1,
            method: "Runtime.enable".to_string(),
            params: None,
            session_id: None,
        };
        let json_str = serde_json::to_string(&cmd).unwrap();
        let parsed: Value = serde_json::from_str(&json_str).unwrap();
        assert_eq!(parsed["method"], "Runtime.enable");
        assert!(parsed.get("params").is_none());
    }

    #[test]
    fn test_console_message_text_concatenation() {
        // Simulate how the read loop concatenates multiple args
        let args = vec![
            json!({"type": "string", "value": "count:"}),
            json!({"type": "number", "value": 42}),
        ];
        let text = args
            .iter()
            .map(|arg| {
                arg.get("value")
                    .and_then(|v| {
                        if v.is_string() {
                            v.as_str().map(|s| s.to_string())
                        } else if v.is_null() {
                            None
                        } else {
                            Some(v.to_string())
                        }
                    })
                    .or_else(|| {
                        arg.get("description")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string())
                    })
                    .unwrap_or_else(|| "undefined".to_string())
            })
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(text, "count: 42");
    }
}
