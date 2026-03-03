//! Chrome DevTools Protocol (CDP) client over WebSocket.
//!
//! Provides a JSON-RPC client that communicates with Chromium via the CDP protocol.
//! Handles command/response correlation, event broadcasting, and session multiplexing.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::net::TcpStream;
use tokio::sync::{broadcast, oneshot, Mutex};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use super::error::BrowserError;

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

/// CDP WebSocket client for communicating with a Chromium browser.
///
/// All methods take `&self` -- the client is cheaply cloneable via Arc internals.
#[derive(Clone)]
pub struct CdpClient {
    write: Arc<Mutex<WsSink>>,
    responses: ResponseMap,
    event_tx: broadcast::Sender<CdpEvent>,
    next_id: Arc<AtomicU64>,
    /// Default timeout for CDP commands (default: 30s).
    pub timeout: Duration,
}

impl CdpClient {
    /// Connect to a running browser via WebSocket at the given URL.
    ///
    /// Spawns a background read loop that demultiplexes responses and events.
    pub async fn connect(ws_url: &str) -> Result<Self, BrowserError> {
        let (ws_stream, _) = tokio_tungstenite::connect_async(ws_url)
            .await
            .map_err(|e| BrowserError::ConnectionFailed(e.to_string()))?;

        let (write, read) = ws_stream.split();

        let (event_tx, _) = broadcast::channel::<CdpEvent>(256);
        let responses: ResponseMap = Arc::new(Mutex::new(std::collections::HashMap::new()));

        let responses_clone = responses.clone();
        let event_tx_clone = event_tx.clone();

        // Spawn background read loop
        tokio::spawn(async move {
            Self::read_loop(read, responses_clone, event_tx_clone).await;
        });

        Ok(CdpClient {
            write: Arc::new(Mutex::new(write)),
            responses,
            event_tx,
            next_id: Arc::new(AtomicU64::new(1)),
            timeout: Duration::from_secs(30),
        })
    }

    /// Background task that reads all WebSocket messages and routes them.
    ///
    /// Messages with an `id` field are command responses routed to the pending
    /// oneshot sender. Messages with a `method` field are events broadcast
    /// to all subscribers.
    async fn read_loop(
        mut read: futures_util::stream::SplitStream<WebSocketStream<MaybeTlsStream<TcpStream>>>,
        responses: ResponseMap,
        event_tx: broadcast::Sender<CdpEvent>,
    ) {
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
            } else if raw.get("method").is_some() {
                // This is an event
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
            write
                .send(Message::Text(msg_text.into()))
                .await
                .map_err(|e| BrowserError::ConnectionFailed(e.to_string()))?;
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
}
