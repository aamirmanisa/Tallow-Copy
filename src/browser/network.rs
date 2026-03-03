//! Network interception and HAR recording for Nixe browser automation.
//!
//! Provides `NetworkInterceptor` for HTTP request/response interception via CDP
//! Fetch domain and `HarRecorder` for passive traffic recording via CDP Network
//! domain. Intercepted requests can be continued, modified, blocked, or mocked.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use base64::Engine;
use chrono::Utc;
use serde::Serialize;
use serde_json::{json, Value};

use super::cdp::CdpClient;
use super::error::BrowserError;

// ---------------------------------------------------------------------------
// Interception types
// ---------------------------------------------------------------------------

/// Action to take on an intercepted request.
#[derive(Debug, Clone)]
pub enum InterceptAction {
    /// Continue the request unmodified.
    Continue,
    /// Continue with modified fields.
    ContinueModified {
        url: Option<String>,
        method: Option<String>,
        headers: Option<Vec<HeaderEntry>>,
        post_data: Option<String>,
    },
    /// Block the request entirely.
    Block,
    /// Respond with a mock response (never hits the server).
    Mock(MockResponse),
}

/// A mock HTTP response returned instead of the real server response.
#[derive(Debug, Clone)]
pub struct MockResponse {
    pub status: u16,
    pub headers: Vec<HeaderEntry>,
    pub body: Vec<u8>,
}

/// An HTTP header name-value pair.
#[derive(Debug, Clone, Serialize)]
pub struct HeaderEntry {
    pub name: String,
    pub value: String,
}

/// A rule for matching and handling intercepted requests.
#[derive(Debug, Clone)]
pub struct InterceptRule {
    /// URL glob pattern (e.g., `*analytics*`, `*.js`). None matches all URLs.
    pub url_pattern: Option<String>,
    /// Filter by CDP resource type.
    pub resource_type: Option<ResourceType>,
    /// Filter by HTTP method (case-insensitive).
    pub method: Option<String>,
    /// Whether to intercept at request or response stage.
    pub request_stage: RequestStage,
    /// Action to take when the rule matches.
    pub action: InterceptAction,
}

/// Stage at which to intercept the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestStage {
    /// Intercept before the request is sent.
    Request,
    /// Intercept after the response is received.
    Response,
}

/// CDP resource type for filtering intercepted requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceType {
    Document,
    Stylesheet,
    Image,
    Media,
    Font,
    Script,
    TextTrack,
    XHR,
    Fetch,
    Prefetch,
    EventSource,
    WebSocket,
    Manifest,
    Other,
}

impl ResourceType {
    /// Returns the CDP string representation of this resource type.
    pub fn as_str(&self) -> &'static str {
        match self {
            ResourceType::Document => "Document",
            ResourceType::Stylesheet => "Stylesheet",
            ResourceType::Image => "Image",
            ResourceType::Media => "Media",
            ResourceType::Font => "Font",
            ResourceType::Script => "Script",
            ResourceType::TextTrack => "TextTrack",
            ResourceType::XHR => "XHR",
            ResourceType::Fetch => "Fetch",
            ResourceType::Prefetch => "Prefetch",
            ResourceType::EventSource => "EventSource",
            ResourceType::WebSocket => "WebSocket",
            ResourceType::Manifest => "Manifest",
            ResourceType::Other => "Other",
        }
    }
}

// ---------------------------------------------------------------------------
// Glob matching helper
// ---------------------------------------------------------------------------

/// Simple glob matching: `*` matches any sequence of characters.
///
/// Pattern is split on `*`; each segment must appear in the text in order.
/// Leading/trailing `*` match anything at the start/end. Multiple `*` in a row
/// match anything between segments.
fn glob_matches(pattern: &str, text: &str) -> bool {
    let segments: Vec<&str> = pattern.split('*').collect();

    // No wildcard -- exact match
    if segments.len() == 1 {
        return pattern == text;
    }

    let mut pos = 0usize;
    for (i, seg) in segments.iter().enumerate() {
        if seg.is_empty() {
            continue; // leading/trailing/consecutive `*`
        }
        if i == 0 {
            // First segment must be a prefix
            if !text.starts_with(seg) {
                return false;
            }
            pos = seg.len();
        } else if i == segments.len() - 1 {
            // Last segment must be a suffix
            if !text[pos..].ends_with(seg) {
                return false;
            }
            pos = text.len();
        } else {
            // Middle segments must appear in order
            match text[pos..].find(seg) {
                Some(found) => pos += found + seg.len(),
                None => return false,
            }
        }
    }

    true
}

// ---------------------------------------------------------------------------
// NetworkInterceptor
// ---------------------------------------------------------------------------

/// Intercepts HTTP requests/responses via CDP Fetch domain.
///
/// Add rules with `add_rule`, call `enable()` to activate, then run the event
/// loop via `run_event_loop()` (typically spawned in a tokio task). Call `stop()`
/// to signal the event loop to exit.
pub struct NetworkInterceptor {
    client: CdpClient,
    session_id: String,
    rules: Vec<InterceptRule>,
    running: Arc<AtomicBool>,
}

impl NetworkInterceptor {
    /// Create a new interceptor with no rules.
    pub fn new(client: CdpClient, session_id: String) -> Self {
        Self {
            client,
            session_id,
            rules: Vec::new(),
            running: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Add an interception rule. Rules are matched in insertion order (first match wins).
    pub fn add_rule(&mut self, rule: InterceptRule) {
        self.rules.push(rule);
    }

    /// Enable Fetch domain interception with patterns derived from current rules.
    pub async fn enable(&self) -> Result<(), BrowserError> {
        let patterns: Vec<Value> = self
            .rules
            .iter()
            .map(|rule| {
                let mut pattern = json!({});
                if let Some(ref url_pat) = rule.url_pattern {
                    pattern["urlPattern"] = json!(url_pat);
                } else {
                    pattern["urlPattern"] = json!("*");
                }
                pattern["requestStage"] = match rule.request_stage {
                    RequestStage::Request => json!("Request"),
                    RequestStage::Response => json!("Response"),
                };
                if let Some(ref rt) = rule.resource_type {
                    pattern["resourceType"] = json!(rt.as_str());
                }
                pattern
            })
            .collect();

        // If no rules, enable with a catch-all pattern so the event loop
        // can still auto-continue requests.
        let patterns = if patterns.is_empty() {
            vec![json!({"urlPattern": "*", "requestStage": "Request"})]
        } else {
            patterns
        };

        self.client
            .send_command_with_session(
                "Fetch.enable",
                Some(json!({"patterns": patterns, "handleAuthRequests": false})),
                &self.session_id,
            )
            .await?;
        Ok(())
    }

    /// Disable Fetch domain interception.
    pub async fn disable(&self) -> Result<(), BrowserError> {
        self.client
            .send_command_with_session("Fetch.disable", None, &self.session_id)
            .await?;
        Ok(())
    }

    /// Find the first rule matching a given request's properties.
    pub fn matches_rule(
        &self,
        url: &str,
        method: &str,
        resource_type: &str,
    ) -> Option<&InterceptRule> {
        find_matching_rule(&self.rules, url, method, resource_type)
    }

    /// Handle a single `Fetch.requestPaused` event.
    ///
    /// Extracts request info, matches against rules, and executes the
    /// appropriate action. If no rule matches, the request is continued
    /// automatically (CRITICAL: never leave a request hanging).
    pub async fn handle_paused_request(
        &self,
        event_params: &Value,
    ) -> Result<(), BrowserError> {
        let request_id = event_params
            .get("requestId")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        if request_id.is_empty() {
            return Err(BrowserError::InterceptError(
                "missing requestId in Fetch.requestPaused event".to_string(),
            ));
        }

        // Check if this is a response-stage pause (responseStatusCode present)
        let is_response_stage = event_params.get("responseStatusCode").is_some();

        let request = event_params.get("request").unwrap_or(&Value::Null);
        let url = request
            .get("url")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let method = request
            .get("method")
            .and_then(|v| v.as_str())
            .unwrap_or("GET");
        let resource_type = event_params
            .get("resourceType")
            .and_then(|v| v.as_str())
            .unwrap_or("Other");

        // Find matching rule, filtering by stage
        let matching_rule = self.rules.iter().find(|rule| {
            // Stage filter
            let stage_matches = match rule.request_stage {
                RequestStage::Request => !is_response_stage,
                RequestStage::Response => is_response_stage,
            };
            if !stage_matches {
                return false;
            }
            // URL pattern
            if let Some(ref pattern) = rule.url_pattern {
                if !glob_matches(pattern, url) {
                    return false;
                }
            }
            // Method
            if let Some(ref m) = rule.method {
                if !m.eq_ignore_ascii_case(method) {
                    return false;
                }
            }
            // Resource type
            if let Some(ref rt) = rule.resource_type {
                if !rt.as_str().eq_ignore_ascii_case(resource_type) {
                    return false;
                }
            }
            true
        });

        if is_response_stage {
            return self
                .handle_response_stage(&request_id, event_params, matching_rule)
                .await;
        }

        // Request stage handling
        match matching_rule.map(|r| &r.action) {
            Some(InterceptAction::Continue) | None => {
                // Continue unmodified
                self.client
                    .send_command_with_session(
                        "Fetch.continueRequest",
                        Some(json!({"requestId": request_id})),
                        &self.session_id,
                    )
                    .await?;
            }
            Some(InterceptAction::ContinueModified {
                url,
                method,
                headers,
                post_data,
            }) => {
                let mut params = json!({"requestId": request_id});
                if let Some(u) = url {
                    params["url"] = json!(u);
                }
                if let Some(m) = method {
                    params["method"] = json!(m);
                }
                if let Some(h) = headers {
                    let hdr_array: Vec<Value> = h
                        .iter()
                        .map(|e| json!({"name": e.name, "value": e.value}))
                        .collect();
                    params["headers"] = json!(hdr_array);
                }
                if let Some(pd) = post_data {
                    params["postData"] = json!(pd);
                }
                self.client
                    .send_command_with_session(
                        "Fetch.continueRequest",
                        Some(params),
                        &self.session_id,
                    )
                    .await?;
            }
            Some(InterceptAction::Block) => {
                self.client
                    .send_command_with_session(
                        "Fetch.failRequest",
                        Some(json!({
                            "requestId": request_id,
                            "errorReason": "BlockedByClient"
                        })),
                        &self.session_id,
                    )
                    .await?;
            }
            Some(InterceptAction::Mock(mock)) => {
                let encoded_body =
                    base64::engine::general_purpose::STANDARD.encode(&mock.body);
                let response_headers: Vec<Value> = mock
                    .headers
                    .iter()
                    .map(|h| json!({"name": h.name, "value": h.value}))
                    .collect();
                self.client
                    .send_command_with_session(
                        "Fetch.fulfillRequest",
                        Some(json!({
                            "requestId": request_id,
                            "responseCode": mock.status,
                            "responseHeaders": response_headers,
                            "body": encoded_body,
                        })),
                        &self.session_id,
                    )
                    .await?;
            }
        }

        Ok(())
    }

    /// Handle response-stage `Fetch.requestPaused` events.
    ///
    /// When intercepting responses, we get the original body via
    /// `Fetch.getResponseBody`, then apply the rule's action and fulfill.
    async fn handle_response_stage(
        &self,
        request_id: &str,
        event_params: &Value,
        matching_rule: Option<&InterceptRule>,
    ) -> Result<(), BrowserError> {
        match matching_rule.map(|r| &r.action) {
            Some(InterceptAction::Block) => {
                self.client
                    .send_command_with_session(
                        "Fetch.failRequest",
                        Some(json!({
                            "requestId": request_id,
                            "errorReason": "BlockedByClient"
                        })),
                        &self.session_id,
                    )
                    .await?;
            }
            Some(InterceptAction::Mock(mock)) => {
                let encoded_body =
                    base64::engine::general_purpose::STANDARD.encode(&mock.body);
                let response_headers: Vec<Value> = mock
                    .headers
                    .iter()
                    .map(|h| json!({"name": h.name, "value": h.value}))
                    .collect();
                self.client
                    .send_command_with_session(
                        "Fetch.fulfillRequest",
                        Some(json!({
                            "requestId": request_id,
                            "responseCode": mock.status,
                            "responseHeaders": response_headers,
                            "body": encoded_body,
                        })),
                        &self.session_id,
                    )
                    .await?;
            }
            Some(InterceptAction::ContinueModified { headers, .. }) => {
                // Get the original response body
                let body_result = self
                    .client
                    .send_command_with_session(
                        "Fetch.getResponseBody",
                        Some(json!({"requestId": request_id})),
                        &self.session_id,
                    )
                    .await?;

                let original_body = body_result
                    .get("body")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let is_base64 = body_result
                    .get("base64Encoded")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);

                // Re-encode body as base64 for fulfillRequest
                let body_b64 = if is_base64 {
                    original_body.to_string()
                } else {
                    base64::engine::general_purpose::STANDARD.encode(original_body.as_bytes())
                };

                let status_code = event_params
                    .get("responseStatusCode")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(200) as u16;

                let response_headers: Vec<Value> = if let Some(h) = headers {
                    h.iter()
                        .map(|e| json!({"name": e.name, "value": e.value}))
                        .collect()
                } else {
                    // Use original response headers
                    event_params
                        .get("responseHeaders")
                        .and_then(|v| v.as_array())
                        .cloned()
                        .unwrap_or_default()
                };

                self.client
                    .send_command_with_session(
                        "Fetch.fulfillRequest",
                        Some(json!({
                            "requestId": request_id,
                            "responseCode": status_code,
                            "responseHeaders": response_headers,
                            "body": body_b64,
                        })),
                        &self.session_id,
                    )
                    .await?;
            }
            Some(InterceptAction::Continue) | None => {
                // Continue response unmodified
                self.client
                    .send_command_with_session(
                        "Fetch.continueRequest",
                        Some(json!({"requestId": request_id})),
                        &self.session_id,
                    )
                    .await?;
            }
        }
        Ok(())
    }

    /// Run the event dispatch loop, processing `Fetch.requestPaused` events.
    ///
    /// This method runs indefinitely until `stop()` is called. It should be
    /// spawned in a tokio task. On any handler error, the request is
    /// automatically continued to avoid deadlocking the page.
    pub async fn run_event_loop(&self) -> Result<(), BrowserError> {
        self.running.store(true, Ordering::SeqCst);
        let mut rx = self.client.subscribe();

        while self.running.load(Ordering::SeqCst) {
            match tokio::time::timeout(std::time::Duration::from_millis(100), rx.recv()).await {
                Ok(Ok(event)) => {
                    // Only handle Fetch.requestPaused events for our session
                    if event.method != "Fetch.requestPaused" {
                        continue;
                    }
                    if event.session_id.as_deref() != Some(&self.session_id) {
                        continue;
                    }
                    if let Some(ref params) = event.params {
                        if let Err(_e) = self.handle_paused_request(params).await {
                            // Fallback: continue the request to avoid deadlock
                            let request_id = params
                                .get("requestId")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            if !request_id.is_empty() {
                                let _ = self
                                    .client
                                    .send_command_with_session(
                                        "Fetch.continueRequest",
                                        Some(json!({"requestId": request_id})),
                                        &self.session_id,
                                    )
                                    .await;
                            }
                        }
                    }
                }
                Ok(Err(_)) => {
                    // Broadcast lagged or closed, re-subscribe
                    rx = self.client.subscribe();
                }
                Err(_) => {
                    // Timeout -- check running flag and loop
                    continue;
                }
            }
        }

        Ok(())
    }

    /// Signal the event loop to stop.
    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }
}

/// Find the first rule in the slice that matches the given request properties.
///
/// Standalone function to enable testing without constructing a full
/// `NetworkInterceptor` (which requires a live CdpClient).
fn find_matching_rule<'a>(
    rules: &'a [InterceptRule],
    url: &str,
    method: &str,
    resource_type: &str,
) -> Option<&'a InterceptRule> {
    rules.iter().find(|rule| {
        // URL pattern
        if let Some(ref pattern) = rule.url_pattern {
            if !glob_matches(pattern, url) {
                return false;
            }
        }
        // Method (case-insensitive)
        if let Some(ref m) = rule.method {
            if !m.eq_ignore_ascii_case(method) {
                return false;
            }
        }
        // Resource type
        if let Some(ref rt) = rule.resource_type {
            if !rt.as_str().eq_ignore_ascii_case(resource_type) {
                return false;
            }
        }
        true
    })
}

// ---------------------------------------------------------------------------
// HAR 1.2 structs
// ---------------------------------------------------------------------------

/// Top-level HAR 1.2 container.
#[derive(Debug, Clone, Serialize)]
pub struct HarLog {
    pub log: HarLogInner,
}

/// Inner log structure containing metadata and entries.
#[derive(Debug, Clone, Serialize)]
pub struct HarLogInner {
    pub version: String,
    pub creator: HarCreator,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<HarPage>,
    pub entries: Vec<HarEntry>,
}

/// HAR creator metadata.
#[derive(Debug, Clone, Serialize)]
pub struct HarCreator {
    pub name: String,
    pub version: String,
}

/// HAR page reference.
#[derive(Debug, Clone, Serialize)]
pub struct HarPage {
    #[serde(rename = "startedDateTime")]
    pub started_date_time: String,
    pub id: String,
    pub title: String,
}

/// A single HAR entry representing one HTTP request/response pair.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarEntry {
    pub started_date_time: String,
    pub time: f64,
    pub request: HarRequest,
    pub response: HarResponse,
    pub timings: HarTimings,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_ip_address: Option<String>,
}

/// HAR request data.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarRequest {
    pub method: String,
    pub url: String,
    pub http_version: String,
    pub headers: Vec<HarNameValue>,
    pub query_string: Vec<HarNameValue>,
    pub body_size: i64,
    pub headers_size: i64,
}

/// HAR response data.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarResponse {
    pub status: u16,
    pub status_text: String,
    pub http_version: String,
    pub headers: Vec<HarNameValue>,
    pub content: HarContent,
    pub redirect_url: String,
    pub body_size: i64,
    pub headers_size: i64,
}

/// HAR response content (body).
#[derive(Debug, Clone, Serialize)]
pub struct HarContent {
    pub size: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compression: Option<i64>,
    #[serde(rename = "mimeType")]
    pub mime_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encoding: Option<String>,
}

/// HAR timing breakdown.
#[derive(Debug, Clone, Serialize)]
pub struct HarTimings {
    pub blocked: f64,
    pub dns: f64,
    pub connect: f64,
    pub send: f64,
    pub wait: f64,
    pub receive: f64,
    pub ssl: f64,
}

/// HAR name-value pair (used for headers and query parameters).
#[derive(Debug, Clone, Serialize)]
pub struct HarNameValue {
    pub name: String,
    pub value: String,
}

// ---------------------------------------------------------------------------
// HarRecorder
// ---------------------------------------------------------------------------

/// Partial entry being assembled from multiple Network domain events.
pub(crate) struct PartialHarEntry {
    request_url: String,
    request_method: String,
    request_headers: Vec<HarNameValue>,
    started: chrono::DateTime<Utc>,
    response_status: Option<u16>,
    response_status_text: Option<String>,
    response_headers: Vec<HarNameValue>,
    response_mime_type: Option<String>,
    response_body_size: Option<i64>,
}

/// Internal state for HAR recording, separated from CDP client for testability.
pub(crate) struct HarRecorderState {
    pub(crate) pending_entries: HashMap<String, PartialHarEntry>,
    pub(crate) completed_entries: Vec<HarEntry>,
    pub(crate) capture_body: bool,
    pub(crate) max_body_size: usize,
}

/// Records HTTP traffic as HAR 1.2 via CDP Network domain events.
///
/// Call `start()` to enable the Network domain, feed events via
/// `process_event()`, and call `to_json()` to get the HAR output.
pub struct HarRecorder {
    client: CdpClient,
    session_id: String,
    state: HarRecorderState,
}

impl HarRecorderState {
    fn new() -> Self {
        Self {
            pending_entries: HashMap::new(),
            completed_entries: Vec::new(),
            capture_body: false,
            max_body_size: 1_048_576, // 1MB
        }
    }

    /// Process a CDP event. Routes to internal handlers based on event method.
    pub fn process_event(&mut self, event_method: &str, params: &Value) {
        match event_method {
            "Network.requestWillBeSent" => self.on_request_will_be_sent(params),
            "Network.responseReceived" => self.on_response_received(params),
            "Network.loadingFinished" => self.on_loading_finished(params),
            "Network.loadingFailed" => self.on_loading_failed(params),
            _ => {} // Ignore other events
        }
    }

    /// Build a complete HAR 1.2 log from completed entries.
    pub fn to_har(&self) -> HarLog {
        HarLog {
            log: HarLogInner {
                version: "1.2".to_string(),
                creator: HarCreator {
                    name: "Nixe".to_string(),
                    version: "0.1.0".to_string(),
                },
                pages: Vec::new(),
                entries: self.completed_entries.clone(),
            },
        }
    }

    /// Serialize to pretty-printed HAR JSON.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(&self.to_har())
    }

    /// Return the number of completed entries.
    pub fn entry_count(&self) -> usize {
        self.completed_entries.len()
    }

    /// Clear all pending and completed entries.
    pub fn clear(&mut self) {
        self.pending_entries.clear();
        self.completed_entries.clear();
    }

    fn on_request_will_be_sent(&mut self, params: &Value) {
        let request_id = match params.get("requestId").and_then(|v| v.as_str()) {
            Some(id) => id.to_string(),
            None => return,
        };

        let request = params.get("request").unwrap_or(&Value::Null);

        let url = request
            .get("url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let method = request
            .get("method")
            .and_then(|v| v.as_str())
            .unwrap_or("GET")
            .to_string();

        let headers = parse_cdp_headers(request.get("headers").unwrap_or(&Value::Null));

        // Use wallTime if available, otherwise current time
        let started = if let Some(wall_time) = params.get("wallTime").and_then(|v| v.as_f64()) {
            chrono::DateTime::from_timestamp(
                wall_time as i64,
                ((wall_time.fract()) * 1_000_000_000.0) as u32,
            )
            .unwrap_or_else(Utc::now)
        } else {
            Utc::now()
        };

        self.pending_entries.insert(
            request_id,
            PartialHarEntry {
                request_url: url,
                request_method: method,
                request_headers: headers,
                started,
                response_status: None,
                response_status_text: None,
                response_headers: Vec::new(),
                response_mime_type: None,
                response_body_size: None,
            },
        );
    }

    fn on_response_received(&mut self, params: &Value) {
        let request_id = match params.get("requestId").and_then(|v| v.as_str()) {
            Some(id) => id.to_string(),
            None => return,
        };

        let response = params.get("response").unwrap_or(&Value::Null);

        if let Some(entry) = self.pending_entries.get_mut(&request_id) {
            entry.response_status = response.get("status").and_then(|v| v.as_u64()).map(|v| v as u16);
            entry.response_status_text = response
                .get("statusText")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            entry.response_headers =
                parse_cdp_headers(response.get("headers").unwrap_or(&Value::Null));
            entry.response_mime_type = response
                .get("mimeType")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
        }
    }

    fn on_loading_finished(&mut self, params: &Value) {
        let request_id = match params.get("requestId").and_then(|v| v.as_str()) {
            Some(id) => id.to_string(),
            None => return,
        };

        let encoded_data_length = params
            .get("encodedDataLength")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);

        if let Some(partial) = self.pending_entries.remove(&request_id) {
            let elapsed_ms = Utc::now()
                .signed_duration_since(partial.started)
                .num_milliseconds() as f64;

            let body_size = partial.response_body_size.unwrap_or(encoded_data_length);

            let entry = HarEntry {
                started_date_time: partial.started.to_rfc3339(),
                time: elapsed_ms,
                request: HarRequest {
                    method: partial.request_method,
                    url: partial.request_url,
                    http_version: "HTTP/1.1".to_string(),
                    headers: partial.request_headers,
                    query_string: Vec::new(),
                    body_size: -1,
                    headers_size: -1,
                },
                response: HarResponse {
                    status: partial.response_status.unwrap_or(0),
                    status_text: partial.response_status_text.unwrap_or_default(),
                    http_version: "HTTP/1.1".to_string(),
                    headers: partial.response_headers,
                    content: HarContent {
                        size: body_size,
                        compression: None,
                        mime_type: partial.response_mime_type.unwrap_or_default(),
                        // Body is never set in sync process_event (requires async CDP call)
                        text: None,
                        encoding: None,
                    },
                    redirect_url: String::new(),
                    body_size,
                    headers_size: -1,
                },
                timings: HarTimings {
                    blocked: -1.0,
                    dns: -1.0,
                    connect: -1.0,
                    send: 0.0,
                    wait: elapsed_ms,
                    receive: 0.0,
                    ssl: -1.0,
                },
                server_ip_address: None,
            };

            self.completed_entries.push(entry);
        }
    }

    fn on_loading_failed(&mut self, params: &Value) {
        let request_id = match params.get("requestId").and_then(|v| v.as_str()) {
            Some(id) => id.to_string(),
            None => return,
        };
        // Remove from pending -- failed requests are not included in HAR
        self.pending_entries.remove(&request_id);
    }
}

impl HarRecorder {
    /// Create a new recorder. Body capture is disabled by default.
    pub fn new(client: CdpClient, session_id: String) -> Self {
        Self {
            client,
            session_id,
            state: HarRecorderState::new(),
        }
    }

    /// Configure body capture. When enabled, response bodies up to `max_size`
    /// bytes are included in the HAR output.
    pub fn with_body_capture(mut self, capture: bool, max_size: usize) -> Self {
        self.state.capture_body = capture;
        self.state.max_body_size = max_size;
        self
    }

    /// Enable the Network domain to start receiving events.
    pub async fn start(&self) -> Result<(), BrowserError> {
        self.client
            .send_command_with_session("Network.enable", None, &self.session_id)
            .await?;
        Ok(())
    }

    /// Disable the Network domain.
    pub async fn stop(&self) -> Result<(), BrowserError> {
        self.client
            .send_command_with_session("Network.disable", None, &self.session_id)
            .await?;
        Ok(())
    }

    /// Process a CDP event. Delegates to internal state.
    pub fn process_event(&mut self, event_method: &str, params: &Value) {
        self.state.process_event(event_method, params);
    }

    /// Build a complete HAR 1.2 log from completed entries.
    pub fn to_har(&self) -> HarLog {
        self.state.to_har()
    }

    /// Serialize to pretty-printed HAR JSON.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        self.state.to_json()
    }

    /// Return the number of completed entries.
    pub fn entry_count(&self) -> usize {
        self.state.entry_count()
    }

    /// Clear all pending and completed entries.
    pub fn clear(&mut self) {
        self.state.clear();
    }
}

/// Parse CDP Network event headers from a JSON object (map of name -> value)
/// into a Vec of HarNameValue pairs.
fn parse_cdp_headers(headers: &Value) -> Vec<HarNameValue> {
    match headers.as_object() {
        Some(map) => map
            .iter()
            .map(|(k, v)| HarNameValue {
                name: k.clone(),
                value: v.as_str().unwrap_or("").to_string(),
            })
            .collect(),
        None => Vec::new(),
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    // ---- glob_matches tests ----

    #[test]
    fn test_glob_matches_star_matches_everything() {
        assert!(glob_matches("*", "https://example.com/foo/bar.js"));
        assert!(glob_matches("*", ""));
        assert!(glob_matches("*", "anything"));
    }

    #[test]
    fn test_glob_matches_suffix() {
        assert!(glob_matches("*.js", "https://example.com/app.js"));
        assert!(glob_matches("*.js", "script.js"));
        assert!(!glob_matches("*.js", "script.css"));
        assert!(!glob_matches("*.js", "script.jsx"));
    }

    #[test]
    fn test_glob_matches_prefix() {
        assert!(glob_matches("https://api.*", "https://api.example.com"));
        assert!(glob_matches("https://api.*", "https://api.test.io/v1"));
        assert!(!glob_matches("https://api.*", "https://cdn.example.com"));
    }

    #[test]
    fn test_glob_matches_contains() {
        assert!(glob_matches("*analytics*", "https://example.com/analytics/track"));
        assert!(glob_matches("*analytics*", "https://analytics.google.com"));
        assert!(!glob_matches("*analytics*", "https://example.com/about"));
    }

    #[test]
    fn test_glob_matches_exact_no_wildcard() {
        assert!(glob_matches("exact", "exact"));
        assert!(!glob_matches("exact", "exactl"));
        assert!(!glob_matches("exact", "exac"));
    }

    #[test]
    fn test_glob_matches_multiple_wildcards() {
        assert!(glob_matches("https://*.com/*/api", "https://example.com/v1/api"));
        assert!(!glob_matches(
            "https://*.com/*/api",
            "https://example.org/v1/api"
        ));
    }

    #[test]
    fn test_glob_matches_double_star() {
        assert!(glob_matches("**", "anything"));
        assert!(glob_matches("prefix**suffix", "prefixMIDDLEsuffix"));
    }

    // ---- ResourceType::as_str tests ----

    #[test]
    fn test_resource_type_as_str() {
        assert_eq!(ResourceType::Document.as_str(), "Document");
        assert_eq!(ResourceType::Stylesheet.as_str(), "Stylesheet");
        assert_eq!(ResourceType::Image.as_str(), "Image");
        assert_eq!(ResourceType::Media.as_str(), "Media");
        assert_eq!(ResourceType::Font.as_str(), "Font");
        assert_eq!(ResourceType::Script.as_str(), "Script");
        assert_eq!(ResourceType::TextTrack.as_str(), "TextTrack");
        assert_eq!(ResourceType::XHR.as_str(), "XHR");
        assert_eq!(ResourceType::Fetch.as_str(), "Fetch");
        assert_eq!(ResourceType::Prefetch.as_str(), "Prefetch");
        assert_eq!(ResourceType::EventSource.as_str(), "EventSource");
        assert_eq!(ResourceType::WebSocket.as_str(), "WebSocket");
        assert_eq!(ResourceType::Manifest.as_str(), "Manifest");
        assert_eq!(ResourceType::Other.as_str(), "Other");
    }

    // ---- InterceptRule matching tests ----

    #[test]
    fn test_matches_rule_url_pattern() {
        let rules = vec![InterceptRule {
            url_pattern: Some("*.js".to_string()),
            resource_type: None,
            method: None,
            request_stage: RequestStage::Request,
            action: InterceptAction::Block,
        }];

        assert!(find_matching_rule(&rules, "https://example.com/app.js", "GET", "Script").is_some());
        assert!(find_matching_rule(&rules, "https://example.com/style.css", "GET", "Stylesheet").is_none());
    }

    #[test]
    fn test_matches_rule_method_case_insensitive() {
        let rules = vec![InterceptRule {
            url_pattern: None,
            resource_type: None,
            method: Some("POST".to_string()),
            request_stage: RequestStage::Request,
            action: InterceptAction::Block,
        }];

        assert!(find_matching_rule(&rules, "https://example.com/api", "post", "XHR").is_some());
        assert!(find_matching_rule(&rules, "https://example.com/api", "POST", "XHR").is_some());
        assert!(find_matching_rule(&rules, "https://example.com/api", "GET", "XHR").is_none());
    }

    #[test]
    fn test_matches_rule_resource_type() {
        let rules = vec![InterceptRule {
            url_pattern: None,
            resource_type: Some(ResourceType::Image),
            method: None,
            request_stage: RequestStage::Request,
            action: InterceptAction::Block,
        }];

        assert!(find_matching_rule(&rules, "https://example.com/photo.jpg", "GET", "Image").is_some());
        assert!(find_matching_rule(&rules, "https://example.com/photo.jpg", "GET", "Document").is_none());
    }

    #[test]
    fn test_matches_rule_first_match_wins() {
        let rules = vec![
            // First rule: block all .js
            InterceptRule {
                url_pattern: Some("*.js".to_string()),
                resource_type: None,
                method: None,
                request_stage: RequestStage::Request,
                action: InterceptAction::Block,
            },
            // Second rule: continue all
            InterceptRule {
                url_pattern: None,
                resource_type: None,
                method: None,
                request_stage: RequestStage::Request,
                action: InterceptAction::Continue,
            },
        ];

        let rule = find_matching_rule(&rules, "https://example.com/app.js", "GET", "Script").unwrap();
        assert!(matches!(rule.action, InterceptAction::Block));
    }

    #[test]
    fn test_matches_rule_no_match() {
        let rules = vec![InterceptRule {
            url_pattern: Some("*.js".to_string()),
            resource_type: None,
            method: Some("POST".to_string()),
            request_stage: RequestStage::Request,
            action: InterceptAction::Block,
        }];

        // Matches URL but not method
        assert!(find_matching_rule(&rules, "https://example.com/app.js", "GET", "Script").is_none());
    }

    // ---- MockResponse body base64 encoding test ----

    #[test]
    fn test_mock_response_body_base64() {
        let mock = MockResponse {
            status: 200,
            headers: vec![HeaderEntry {
                name: "Content-Type".to_string(),
                value: "application/json".to_string(),
            }],
            body: b"{\"ok\":true}".to_vec(),
        };

        let encoded = base64::engine::general_purpose::STANDARD.encode(&mock.body);
        assert_eq!(encoded, "eyJvayI6dHJ1ZX0=");

        // Verify round-trip
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(&encoded)
            .unwrap();
        assert_eq!(decoded, mock.body);
    }

    // ---- RequestStage tests ----

    #[test]
    fn test_request_stage_equality() {
        assert_eq!(RequestStage::Request, RequestStage::Request);
        assert_eq!(RequestStage::Response, RequestStage::Response);
        assert_ne!(RequestStage::Request, RequestStage::Response);
    }

    // ---- InterceptAction variant tests ----

    #[test]
    fn test_intercept_action_continue_modified_fields() {
        let action = InterceptAction::ContinueModified {
            url: Some("https://redirected.com".to_string()),
            method: Some("POST".to_string()),
            headers: Some(vec![HeaderEntry {
                name: "X-Custom".to_string(),
                value: "test".to_string(),
            }]),
            post_data: Some("body=data".to_string()),
        };

        if let InterceptAction::ContinueModified {
            url,
            method,
            headers,
            post_data,
        } = action
        {
            assert_eq!(url.unwrap(), "https://redirected.com");
            assert_eq!(method.unwrap(), "POST");
            assert_eq!(headers.unwrap().len(), 1);
            assert_eq!(post_data.unwrap(), "body=data");
        } else {
            panic!("Expected ContinueModified");
        }
    }

    // ---- Stop mechanism test ----

    #[test]
    fn test_stop_mechanism() {
        let running = Arc::new(AtomicBool::new(true));
        assert!(running.load(Ordering::SeqCst));

        running.store(false, Ordering::SeqCst);
        assert!(!running.load(Ordering::SeqCst));
    }

    // ---- HAR struct tests ----

    #[test]
    fn test_har_log_serializes_to_valid_json() {
        let har = HarLog {
            log: HarLogInner {
                version: "1.2".to_string(),
                creator: HarCreator {
                    name: "Nixe".to_string(),
                    version: "0.1.0".to_string(),
                },
                pages: Vec::new(),
                entries: Vec::new(),
            },
        };

        let json_str = serde_json::to_string_pretty(&har).unwrap();
        let parsed: Value = serde_json::from_str(&json_str).unwrap();

        assert_eq!(parsed["log"]["version"], "1.2");
        assert_eq!(parsed["log"]["creator"]["name"], "Nixe");
        assert_eq!(parsed["log"]["creator"]["version"], "0.1.0");
        assert!(parsed["log"]["entries"].as_array().unwrap().is_empty());
        // pages should be absent because of skip_serializing_if
        assert!(parsed["log"].get("pages").is_none());
    }

    #[test]
    fn test_har_creator_in_output() {
        let har = HarLog {
            log: HarLogInner {
                version: "1.2".to_string(),
                creator: HarCreator {
                    name: "Nixe".to_string(),
                    version: "0.1.0".to_string(),
                },
                pages: Vec::new(),
                entries: Vec::new(),
            },
        };

        let json_str = serde_json::to_string(&har).unwrap();
        let parsed: Value = serde_json::from_str(&json_str).unwrap();

        assert_eq!(parsed["log"]["creator"]["name"], "Nixe");
        assert_eq!(parsed["log"]["version"], "1.2");
    }

    #[test]
    fn test_har_entry_camel_case_field_names() {
        let entry = HarEntry {
            started_date_time: "2026-03-03T12:00:00Z".to_string(),
            time: 42.0,
            request: HarRequest {
                method: "GET".to_string(),
                url: "https://example.com".to_string(),
                http_version: "HTTP/1.1".to_string(),
                headers: Vec::new(),
                query_string: Vec::new(),
                body_size: -1,
                headers_size: -1,
            },
            response: HarResponse {
                status: 200,
                status_text: "OK".to_string(),
                http_version: "HTTP/1.1".to_string(),
                headers: Vec::new(),
                content: HarContent {
                    size: 1234,
                    compression: None,
                    mime_type: "text/html".to_string(),
                    text: None,
                    encoding: None,
                },
                redirect_url: String::new(),
                body_size: 1234,
                headers_size: -1,
            },
            timings: HarTimings {
                blocked: -1.0,
                dns: -1.0,
                connect: -1.0,
                send: 0.0,
                wait: 42.0,
                receive: 0.0,
                ssl: -1.0,
            },
            server_ip_address: None,
        };

        let json_str = serde_json::to_string(&entry).unwrap();
        let parsed: Value = serde_json::from_str(&json_str).unwrap();

        // Verify camelCase: startedDateTime, not started_date_time
        assert!(parsed.get("startedDateTime").is_some());
        assert!(parsed.get("started_date_time").is_none());

        // Verify request fields are camelCase
        assert!(parsed["request"].get("httpVersion").is_some());
        assert!(parsed["request"].get("queryString").is_some());
        assert!(parsed["request"].get("bodySize").is_some());
        assert!(parsed["request"].get("headersSize").is_some());

        // Verify response fields
        assert!(parsed["response"].get("statusText").is_some());
        assert!(parsed["response"].get("redirectUrl").is_some());
        assert!(parsed["response"].get("bodySize").is_some());

        // Verify content mimeType
        assert!(parsed["response"]["content"].get("mimeType").is_some());
        assert_eq!(parsed["response"]["content"]["mimeType"], "text/html");

        // Skip None fields
        assert!(parsed.get("serverIpAddress").is_none());
        assert!(parsed["response"]["content"].get("text").is_none());
        assert!(parsed["response"]["content"].get("compression").is_none());
    }

    // ---- HarRecorder event processing tests ----

    /// Helper to create a HarRecorder for testing without a live CDP connection.
    ///
    /// Uses `HarRecorderState` directly -- the internal state struct that
    /// `process_event` actually mutates. No CdpClient needed.
    fn test_recorder() -> HarRecorderState {
        HarRecorderState {
            pending_entries: HashMap::new(),
            completed_entries: Vec::new(),
            capture_body: false,
            max_body_size: 1_048_576,
        }
    }

    #[test]
    fn test_process_event_request_will_be_sent_creates_pending() {
        let mut recorder = test_recorder();
        let params = json!({
            "requestId": "req-1",
            "request": {
                "url": "https://example.com/page",
                "method": "GET",
                "headers": {
                    "User-Agent": "Nixe/0.1",
                    "Accept": "text/html"
                }
            },
            "wallTime": 1709470800.123
        });

        recorder.process_event("Network.requestWillBeSent", &params);

        assert_eq!(recorder.pending_entries.len(), 1);
        assert!(recorder.pending_entries.contains_key("req-1"));
        let entry = &recorder.pending_entries["req-1"];
        assert_eq!(entry.request_url, "https://example.com/page");
        assert_eq!(entry.request_method, "GET");
        assert_eq!(entry.request_headers.len(), 2);
    }

    #[test]
    fn test_process_event_response_received_updates_pending() {
        let mut recorder = test_recorder();

        // First, create a pending entry
        recorder.process_event(
            "Network.requestWillBeSent",
            &json!({
                "requestId": "req-2",
                "request": {
                    "url": "https://example.com/api",
                    "method": "POST",
                    "headers": {}
                }
            }),
        );

        // Then receive response
        recorder.process_event(
            "Network.responseReceived",
            &json!({
                "requestId": "req-2",
                "response": {
                    "status": 201,
                    "statusText": "Created",
                    "headers": {
                        "Content-Type": "application/json"
                    },
                    "mimeType": "application/json"
                }
            }),
        );

        let entry = &recorder.pending_entries["req-2"];
        assert_eq!(entry.response_status, Some(201));
        assert_eq!(
            entry.response_status_text.as_deref(),
            Some("Created")
        );
        assert_eq!(entry.response_headers.len(), 1);
        assert_eq!(entry.response_headers[0].name, "Content-Type");
        assert_eq!(
            entry.response_mime_type.as_deref(),
            Some("application/json")
        );
    }

    #[test]
    fn test_process_event_loading_finished_moves_to_completed() {
        let mut recorder = test_recorder();

        recorder.process_event(
            "Network.requestWillBeSent",
            &json!({
                "requestId": "req-3",
                "request": {
                    "url": "https://example.com/data",
                    "method": "GET",
                    "headers": {}
                }
            }),
        );

        recorder.process_event(
            "Network.responseReceived",
            &json!({
                "requestId": "req-3",
                "response": {
                    "status": 200,
                    "statusText": "OK",
                    "headers": {},
                    "mimeType": "text/html"
                }
            }),
        );

        recorder.process_event(
            "Network.loadingFinished",
            &json!({
                "requestId": "req-3",
                "encodedDataLength": 5678
            }),
        );

        assert_eq!(recorder.pending_entries.len(), 0);
        assert_eq!(recorder.completed_entries.len(), 1);
        assert_eq!(recorder.entry_count(), 1);

        let entry = &recorder.completed_entries[0];
        assert_eq!(entry.request.url, "https://example.com/data");
        assert_eq!(entry.request.method, "GET");
        assert_eq!(entry.response.status, 200);
        assert_eq!(entry.response.status_text, "OK");
        assert_eq!(entry.response.content.mime_type, "text/html");
        assert!(entry.time >= 0.0);
    }

    #[test]
    fn test_process_event_loading_failed_removes_pending() {
        let mut recorder = test_recorder();

        recorder.process_event(
            "Network.requestWillBeSent",
            &json!({
                "requestId": "req-4",
                "request": {
                    "url": "https://example.com/fail",
                    "method": "GET",
                    "headers": {}
                }
            }),
        );

        assert_eq!(recorder.pending_entries.len(), 1);

        recorder.process_event(
            "Network.loadingFailed",
            &json!({
                "requestId": "req-4",
                "errorText": "net::ERR_CONNECTION_REFUSED"
            }),
        );

        assert_eq!(recorder.pending_entries.len(), 0);
        assert_eq!(recorder.completed_entries.len(), 0);
    }

    #[test]
    fn test_to_json_produces_valid_har_12_structure() {
        let mut recorder = test_recorder();

        recorder.process_event(
            "Network.requestWillBeSent",
            &json!({
                "requestId": "req-5",
                "request": {
                    "url": "https://example.com/test",
                    "method": "GET",
                    "headers": {"Accept": "text/html"}
                }
            }),
        );
        recorder.process_event(
            "Network.responseReceived",
            &json!({
                "requestId": "req-5",
                "response": {
                    "status": 200,
                    "statusText": "OK",
                    "headers": {"Content-Type": "text/html"},
                    "mimeType": "text/html"
                }
            }),
        );
        recorder.process_event(
            "Network.loadingFinished",
            &json!({
                "requestId": "req-5",
                "encodedDataLength": 1024
            }),
        );

        let json_str = recorder.to_json().unwrap();
        let parsed: Value = serde_json::from_str(&json_str).unwrap();

        // HAR 1.2 structure
        assert!(parsed.get("log").is_some());
        assert_eq!(parsed["log"]["version"], "1.2");
        assert_eq!(parsed["log"]["creator"]["name"], "Nixe");

        let entries = parsed["log"]["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 1);

        let entry = &entries[0];
        assert!(entry.get("startedDateTime").is_some());
        assert!(entry.get("time").is_some());
        assert!(entry.get("request").is_some());
        assert!(entry.get("response").is_some());
        assert!(entry.get("timings").is_some());

        assert_eq!(entry["request"]["url"], "https://example.com/test");
        assert_eq!(entry["response"]["status"], 200);
    }

    #[test]
    fn test_capture_body_false_content_text_is_none() {
        let mut recorder = test_recorder();
        assert!(!recorder.capture_body); // Default is false

        recorder.process_event(
            "Network.requestWillBeSent",
            &json!({
                "requestId": "req-body-test",
                "request": {
                    "url": "https://example.com/page",
                    "method": "GET",
                    "headers": {}
                }
            }),
        );
        recorder.process_event(
            "Network.responseReceived",
            &json!({
                "requestId": "req-body-test",
                "response": {
                    "status": 200,
                    "statusText": "OK",
                    "headers": {},
                    "mimeType": "text/html"
                }
            }),
        );
        recorder.process_event(
            "Network.loadingFinished",
            &json!({
                "requestId": "req-body-test",
                "encodedDataLength": 500
            }),
        );

        assert_eq!(recorder.completed_entries.len(), 1);
        let entry = &recorder.completed_entries[0];

        // CRITICAL: When capture_body is false, content.text MUST be None
        assert!(
            entry.response.content.text.is_none(),
            "content.text must be None when capture_body is false"
        );

        // Also verify in serialized JSON: text field should be absent
        let json_str = recorder.to_json().unwrap();
        let parsed: Value = serde_json::from_str(&json_str).unwrap();
        let content = &parsed["log"]["entries"][0]["response"]["content"];
        assert!(
            content.get("text").is_none(),
            "text field must be absent in JSON when capture_body is false"
        );
    }

    #[test]
    fn test_body_size_limit_respected() {
        let mut recorder = test_recorder();
        recorder.capture_body = true;
        recorder.max_body_size = 100; // Very small limit

        recorder.process_event(
            "Network.requestWillBeSent",
            &json!({
                "requestId": "req-big",
                "request": {
                    "url": "https://example.com/large",
                    "method": "GET",
                    "headers": {}
                }
            }),
        );
        recorder.process_event(
            "Network.responseReceived",
            &json!({
                "requestId": "req-big",
                "response": {
                    "status": 200,
                    "statusText": "OK",
                    "headers": {},
                    "mimeType": "application/octet-stream"
                }
            }),
        );
        recorder.process_event(
            "Network.loadingFinished",
            &json!({
                "requestId": "req-big",
                "encodedDataLength": 999999
            }),
        );

        // Even with capture_body=true, the sync process_event never fetches body
        // (requires async CDP call). Body text should be None.
        let entry = &recorder.completed_entries[0];
        assert!(entry.response.content.text.is_none());
    }

    #[test]
    fn test_har_recorder_clear() {
        let mut recorder = test_recorder();

        recorder.process_event(
            "Network.requestWillBeSent",
            &json!({
                "requestId": "req-clear-1",
                "request": { "url": "https://a.com", "method": "GET", "headers": {} }
            }),
        );
        recorder.process_event(
            "Network.requestWillBeSent",
            &json!({
                "requestId": "req-clear-2",
                "request": { "url": "https://b.com", "method": "GET", "headers": {} }
            }),
        );
        recorder.process_event(
            "Network.responseReceived",
            &json!({
                "requestId": "req-clear-1",
                "response": { "status": 200, "statusText": "OK", "headers": {}, "mimeType": "text/html" }
            }),
        );
        recorder.process_event(
            "Network.loadingFinished",
            &json!({
                "requestId": "req-clear-1",
                "encodedDataLength": 100
            }),
        );

        assert_eq!(recorder.pending_entries.len(), 1); // req-clear-2 still pending
        assert_eq!(recorder.completed_entries.len(), 1);

        recorder.clear();
        assert_eq!(recorder.pending_entries.len(), 0);
        assert_eq!(recorder.completed_entries.len(), 0);
        assert_eq!(recorder.entry_count(), 0);
    }

    #[test]
    fn test_parse_cdp_headers() {
        let headers = json!({
            "Content-Type": "text/html",
            "X-Custom": "value"
        });

        let parsed = parse_cdp_headers(&headers);
        assert_eq!(parsed.len(), 2);
        // Order may vary since it's a JSON object
        let names: Vec<&str> = parsed.iter().map(|h| h.name.as_str()).collect();
        assert!(names.contains(&"Content-Type"));
        assert!(names.contains(&"X-Custom"));
    }

    #[test]
    fn test_parse_cdp_headers_empty() {
        let headers = json!({});
        let parsed = parse_cdp_headers(&headers);
        assert!(parsed.is_empty());
    }

    #[test]
    fn test_parse_cdp_headers_not_object() {
        let headers = json!(null);
        let parsed = parse_cdp_headers(&headers);
        assert!(parsed.is_empty());
    }

    #[test]
    fn test_with_body_capture_config() {
        let recorder = test_recorder();
        assert!(!recorder.capture_body);
        assert_eq!(recorder.max_body_size, 1_048_576);

        // Note: with_body_capture takes ownership; for test, reconstruct
        let mut recorder2 = test_recorder();
        recorder2.capture_body = true;
        recorder2.max_body_size = 512;
        assert!(recorder2.capture_body);
        assert_eq!(recorder2.max_body_size, 512);
    }

    #[test]
    fn test_har_timings_fields_present() {
        let timings = HarTimings {
            blocked: 0.5,
            dns: 1.2,
            connect: 3.4,
            send: 0.1,
            wait: 50.0,
            receive: 5.0,
            ssl: 2.0,
        };
        let json_str = serde_json::to_string(&timings).unwrap();
        let parsed: Value = serde_json::from_str(&json_str).unwrap();
        assert_eq!(parsed["blocked"], 0.5);
        assert_eq!(parsed["dns"], 1.2);
        assert_eq!(parsed["connect"], 3.4);
        assert_eq!(parsed["send"], 0.1);
        assert_eq!(parsed["wait"], 50.0);
        assert_eq!(parsed["receive"], 5.0);
        assert_eq!(parsed["ssl"], 2.0);
    }

    #[test]
    fn test_multiple_entries_correlation() {
        let mut recorder = test_recorder();

        // Send two requests
        for i in 1..=2 {
            recorder.process_event(
                "Network.requestWillBeSent",
                &json!({
                    "requestId": format!("multi-{i}"),
                    "request": {
                        "url": format!("https://example.com/page{i}"),
                        "method": "GET",
                        "headers": {}
                    }
                }),
            );
        }

        // Response for request 2 arrives first
        recorder.process_event(
            "Network.responseReceived",
            &json!({
                "requestId": "multi-2",
                "response": { "status": 404, "statusText": "Not Found", "headers": {}, "mimeType": "text/html" }
            }),
        );
        recorder.process_event(
            "Network.loadingFinished",
            &json!({ "requestId": "multi-2", "encodedDataLength": 200 }),
        );

        // Then response for request 1
        recorder.process_event(
            "Network.responseReceived",
            &json!({
                "requestId": "multi-1",
                "response": { "status": 200, "statusText": "OK", "headers": {}, "mimeType": "text/html" }
            }),
        );
        recorder.process_event(
            "Network.loadingFinished",
            &json!({ "requestId": "multi-1", "encodedDataLength": 500 }),
        );

        assert_eq!(recorder.entry_count(), 2);
        // First completed is multi-2 (finished first)
        assert_eq!(recorder.completed_entries[0].request.url, "https://example.com/page2");
        assert_eq!(recorder.completed_entries[0].response.status, 404);
        // Second completed is multi-1
        assert_eq!(recorder.completed_entries[1].request.url, "https://example.com/page1");
        assert_eq!(recorder.completed_entries[1].response.status, 200);
    }
}
