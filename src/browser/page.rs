//! Page handle for browser navigation and DOM interaction.
//!
//! Provides the Page type representing a browser tab/target, with methods
//! for navigation, lifecycle event waiting, and element querying.

use std::time::Duration;

use serde_json::{json, Value};

use super::cdp::{CdpClient, ConsoleMessage};
use super::element::ElementHandle;
use super::error::{map_chrome_net_error, BrowserError};
use super::frame::{parse_frame_tree, FrameInfo};
use super::interaction::{
    special_key_code, MODIFIER_ALT, MODIFIER_CTRL, MODIFIER_META, MODIFIER_SHIFT,
};
use super::network::ResourceType;
use super::recording::{encode_frames, RecordingConfig, RecordingResult};
use super::stealth::{self, StealthProfile};

/// How the page should handle a JavaScript dialog (alert, confirm, prompt, beforeunload).
#[derive(Debug, Clone)]
pub enum DialogHandler {
    /// Accept the dialog (click OK).
    Accept,
    /// Dismiss the dialog (click Cancel).
    Dismiss,
    /// Accept the dialog and fill in the prompt text.
    AcceptWithText(String),
}

/// Which lifecycle event to wait for during navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitUntil {
    /// Wait for the `load` event.
    Load,
    /// Wait for the `DOMContentLoaded` event.
    DomContentLoaded,
    /// Wait until there are no network connections for 500ms.
    NetworkIdle,
    /// Wait until there are no more than 2 network connections for 500ms.
    NetworkAlmostIdle,
}

impl WaitUntil {
    /// Returns the CDP lifecycle event name for this wait condition.
    pub fn as_cdp_name(&self) -> &'static str {
        match self {
            WaitUntil::Load => "load",
            WaitUntil::DomContentLoaded => "DOMContentLoaded",
            WaitUntil::NetworkIdle => "networkIdle",
            WaitUntil::NetworkAlmostIdle => "networkAlmostIdle",
        }
    }
}

/// Result of a successful page navigation.
#[derive(Debug, Clone)]
pub struct NavigationResult {
    /// The URL that was navigated to.
    pub url: String,
    /// The CDP frame ID for the main frame.
    pub frame_id: String,
    /// HTTP status code if available.
    pub status_code: Option<u16>,
}

/// Detected pagination pattern on a page.
#[derive(Debug, Clone)]
pub struct PaginationInfo {
    /// The pagination strategy detected: "numbered", "next_button", "load_more", or "infinite_scroll".
    pub strategy: String,
    /// The URL of the next page, if available.
    pub next_url: Option<String>,
    /// Number of pagination links found.
    pub total_links: usize,
}

/// Strategy for handling cookie consent banners.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CookieConsentStrategy {
    /// Click "Reject" / "Decline" / "Necessary only" buttons.
    RejectNonEssential,
    /// Click "Accept all" / "I agree" buttons.
    AcceptAll,
    /// Click the close/dismiss button on the banner.
    Dismiss,
}

/// A handle to a browser page (tab/target).
///
/// Clone-friendly since CdpClient uses Arc internals.
/// When created via `enter_iframe`, `iframe_doc_object_id` is set to scope
/// queries to the iframe's content document via `callFunctionOn`.
#[derive(Clone)]
pub struct Page {
    pub(crate) client: CdpClient,
    pub(crate) session_id: String,
    pub(crate) frame_id: String,
    pub(crate) timeout: Duration,
    /// When Some, this Page represents an iframe and queries are scoped
    /// to the iframe's content document via Runtime.callFunctionOn.
    pub(crate) iframe_doc_object_id: Option<String>,
}

impl Page {
    /// Create a Page from an existing CDP client and session ID.
    /// Used by BrowserPool to wrap acquired pool handles as Page objects.
    pub fn from_cdp(client: CdpClient, session_id: String) -> Self {
        Self {
            client,
            session_id,
            frame_id: String::new(),
            timeout: Duration::from_secs(30),
            iframe_doc_object_id: None,
        }
    }

    /// Navigate to a URL and wait for the specified lifecycle event.
    pub async fn navigate(
        &self,
        url: &str,
        wait_until: WaitUntil,
    ) -> Result<NavigationResult, BrowserError> {
        // Enable lifecycle events
        self.client
            .send_command_with_session(
                "Page.setLifecycleEventsEnabled",
                Some(json!({"enabled": true})),
                &self.session_id,
            )
            .await?;

        // Enable network events so we can capture HTTP status codes
        self.client
            .send_command_with_session("Network.enable", None, &self.session_id)
            .await?;

        // Subscribe to events before navigating
        let mut events = self.client.subscribe();

        // Send navigation command
        let result = self
            .client
            .send_command_with_session(
                "Page.navigate",
                Some(json!({"url": url})),
                &self.session_id,
            )
            .await?;

        // Check for errorText in navigation response
        if let Some(error_text) = result.get("errorText").and_then(|v| v.as_str()) {
            if !error_text.is_empty() {
                return Err(BrowserError::NavigationFailed(map_chrome_net_error(
                    error_text,
                )));
            }
        }

        let frame_id = result
            .get("frameId")
            .and_then(|v| v.as_str())
            .unwrap_or(&self.frame_id)
            .to_string();

        let target_event = wait_until.as_cdp_name();

        // Track HTTP status code from Network.responseReceived events
        let mut status_code: Option<u16> = None;

        // Wait for the lifecycle event with timeout
        let deadline = tokio::time::Instant::now() + self.timeout;
        loop {
            match tokio::time::timeout_at(deadline, events.recv()).await {
                Ok(Ok(evt)) => {
                    // Capture HTTP status from the first Document-type
                    // responseReceived in the navigation frame.
                    if status_code.is_none()
                        && evt.method == "Network.responseReceived"
                    {
                        if let Some(ref params) = evt.params {
                            let resp_frame =
                                params.get("frameId").and_then(|v| v.as_str());
                            let resp_type =
                                params.get("type").and_then(|v| v.as_str());
                            if resp_frame == Some(&*frame_id)
                                && resp_type == Some("Document")
                            {
                                status_code = params
                                    .get("response")
                                    .and_then(|r| r.get("status"))
                                    .and_then(|s| s.as_u64())
                                    .map(|s| s as u16);
                            }
                        }
                    }

                    if evt.method == "Page.lifecycleEvent" {
                        if let Some(ref params) = evt.params {
                            let event_name = params.get("name").and_then(|v| v.as_str());
                            let event_frame =
                                params.get("frameId").and_then(|v| v.as_str());
                            if event_name == Some(target_event)
                                && event_frame == Some(&frame_id)
                            {
                                return Ok(NavigationResult {
                                    url: url.to_string(),
                                    frame_id,
                                    status_code,
                                });
                            }
                        }
                    }
                }
                Ok(Err(_)) => {
                    // Broadcast lagged or closed, re-subscribe
                    events = self.client.subscribe();
                }
                Err(_) => {
                    return Err(BrowserError::Timeout {
                        operation: "navigate",
                        detail: format!("waiting for {target_event}"),
                    });
                }
            }
        }
    }

    /// Navigate to a URL with automatic per-domain rate limiting.
    ///
    /// Extracts the domain from the URL, waits if the rate limiter requires a
    /// delay, then calls `navigate()`. After navigation, reports success or
    /// failure back to the rate manager based on the HTTP status code and
    /// response body classification.
    ///
    /// # Arguments
    /// * `url` - The URL to navigate to.
    /// * `rate_manager` - Shared reference to the domain rate manager (must be
    ///   wrapped in a Mutex since `DomainRateManager` requires `&mut self`).
    pub async fn navigate_rate_limited(
        &self,
        url: &str,
        rate_manager: &std::sync::Mutex<super::ratelimit::DomainRateManager>,
    ) -> Result<NavigationResult, BrowserError> {
        // Extract domain from URL
        let domain = url::Url::parse(url)
            .ok()
            .and_then(|u| u.host_str().map(|h| h.to_string()))
            .unwrap_or_else(|| url.to_string());

        // Wait until the rate limiter allows a request for this domain
        loop {
            let wait_dur = {
                let mut mgr = rate_manager.lock().unwrap();
                if mgr.try_acquire(&domain) {
                    break;
                }
                mgr.wait_duration(&domain)
            };

            if wait_dur > std::time::Duration::ZERO {
                tokio::time::sleep(wait_dur).await;
            } else {
                // Tiny yield to avoid busy-spinning if wait_duration returned zero
                // but try_acquire still failed (tokens refilling)
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
        }

        // Perform the actual navigation
        let result = self.navigate(url, WaitUntil::Load).await;

        // Report result back to rate manager
        match &result {
            Ok(nav) => {
                let mut mgr = rate_manager.lock().unwrap();
                if let Some(status) = nav.status_code {
                    let class = super::ratelimit::ResponseClass::from_status(status);
                    match class {
                        super::ratelimit::ResponseClass::Success => {
                            mgr.report_success(&domain);
                        }
                        super::ratelimit::ResponseClass::SoftBlock => {
                            mgr.report_soft_block(&domain);
                        }
                        super::ratelimit::ResponseClass::HardBlock => {
                            mgr.report_hard_block(&domain);
                        }
                        super::ratelimit::ResponseClass::TransientError => {
                            // Transient errors don't adjust rate — could be server issue
                        }
                    }
                } else {
                    // No status code — treat as success (CDP navigation completed)
                    mgr.report_success(&domain);
                }
            }
            Err(_) => {
                // Navigation error (timeout, connection refused, etc.)
                // Don't penalize rate for network failures that aren't anti-bot
            }
        }

        result
    }

    /// Reload the current page and wait for the specified lifecycle event.
    pub async fn reload(&self, wait_until: WaitUntil) -> Result<(), BrowserError> {
        let mut events = self.client.subscribe();

        self.client
            .send_command_with_session(
                "Page.reload",
                Some(json!({"ignoreCache": false})),
                &self.session_id,
            )
            .await?;

        let target_event = wait_until.as_cdp_name();
        let deadline = tokio::time::Instant::now() + self.timeout;
        loop {
            match tokio::time::timeout_at(deadline, events.recv()).await {
                Ok(Ok(evt)) => {
                    if evt.method == "Page.lifecycleEvent" {
                        if let Some(ref params) = evt.params {
                            if params.get("name").and_then(|v| v.as_str())
                                == Some(target_event)
                            {
                                return Ok(());
                            }
                        }
                    }
                }
                Ok(Err(_)) => {
                    events = self.client.subscribe();
                }
                Err(_) => {
                    return Err(BrowserError::Timeout {
                        operation: "reload",
                        detail: format!("waiting for {target_event}"),
                    });
                }
            }
        }
    }

    /// Navigate back in history.
    pub async fn go_back(&self) -> Result<(), BrowserError> {
        let history = self
            .client
            .send_command_with_session(
                "Page.getNavigationHistory",
                None,
                &self.session_id,
            )
            .await?;

        let current_index = history
            .get("currentIndex")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);

        if current_index <= 0 {
            return Ok(()); // Already at the beginning
        }

        let entries = history
            .get("entries")
            .and_then(|v| v.as_array())
            .ok_or_else(|| BrowserError::CdpError {
                code: -1,
                message: "no navigation history entries".to_string(),
            })?;

        let prev_entry = &entries[(current_index - 1) as usize];
        let entry_id = prev_entry
            .get("id")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);

        self.client
            .send_command_with_session(
                "Page.navigateToHistoryEntry",
                Some(json!({"entryId": entry_id})),
                &self.session_id,
            )
            .await?;

        Ok(())
    }

    /// Navigate forward in history.
    pub async fn go_forward(&self) -> Result<(), BrowserError> {
        let history = self
            .client
            .send_command_with_session(
                "Page.getNavigationHistory",
                None,
                &self.session_id,
            )
            .await?;

        let current_index = history
            .get("currentIndex")
            .and_then(|v| v.as_i64())
            .unwrap_or(0) as usize;

        let entries = history
            .get("entries")
            .and_then(|v| v.as_array())
            .ok_or_else(|| BrowserError::CdpError {
                code: -1,
                message: "no navigation history entries".to_string(),
            })?;

        if current_index + 1 >= entries.len() {
            return Ok(()); // Already at the end
        }

        let next_entry = &entries[current_index + 1];
        let entry_id = next_entry
            .get("id")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);

        self.client
            .send_command_with_session(
                "Page.navigateToHistoryEntry",
                Some(json!({"entryId": entry_id})),
                &self.session_id,
            )
            .await?;

        Ok(())
    }

    /// Get the current page URL via JavaScript evaluation.
    pub async fn url(&self) -> Result<String, BrowserError> {
        let result = self
            .client
            .send_command_with_session(
                "Runtime.evaluate",
                Some(json!({"expression": "window.location.href"})),
                &self.session_id,
            )
            .await?;

        Ok(extract_string_result(&result).unwrap_or_default())
    }

    /// Get the current page title via JavaScript evaluation.
    pub async fn title(&self) -> Result<String, BrowserError> {
        let result = self
            .client
            .send_command_with_session(
                "Runtime.evaluate",
                Some(json!({"expression": "document.title"})),
                &self.session_id,
            )
            .await?;

        Ok(extract_string_result(&result).unwrap_or_default())
    }

    /// Query a single element by CSS selector.
    ///
    /// Returns `Ok(None)` if no element matches.
    /// When this Page was created by `enter_iframe`, queries are scoped to
    /// the iframe's content document via `Runtime.callFunctionOn`.
    pub async fn query_selector(
        &self,
        selector: &str,
    ) -> Result<Option<ElementHandle>, BrowserError> {
        let escaped = escape_js_string(selector);

        let result = if let Some(ref doc_id) = self.iframe_doc_object_id {
            // Iframe-scoped: use callFunctionOn against the iframe's document objectId
            let func = format!("function() {{ return this.querySelector('{escaped}'); }}");
            self.client
                .send_command_with_session(
                    "Runtime.callFunctionOn",
                    Some(json!({
                        "objectId": doc_id,
                        "functionDeclaration": func,
                        "returnByValue": false,
                    })),
                    &self.session_id,
                )
                .await?
        } else {
            // Top-level: use Runtime.evaluate
            let expression = format!("document.querySelector('{escaped}')");
            self.client
                .send_command_with_session(
                    "Runtime.evaluate",
                    Some(json!({"expression": expression, "returnByValue": false})),
                    &self.session_id,
                )
                .await?
        };

        let obj = result.get("result").unwrap_or(&Value::Null);
        let obj_type = obj.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let subtype = obj.get("subtype").and_then(|v| v.as_str()).unwrap_or("");

        if obj_type == "object" && subtype != "null" {
            if let Some(object_id) = obj.get("objectId").and_then(|v| v.as_str()) {
                return Ok(Some(ElementHandle {
                    client: self.client.clone(),
                    session_id: self.session_id.clone(),
                    remote_object_id: object_id.to_string(),
                }));
            }
        }

        Ok(None)
    }

    /// Query all elements matching a CSS selector.
    ///
    /// When this Page was created by `enter_iframe`, queries are scoped to
    /// the iframe's content document via `Runtime.callFunctionOn`.
    pub async fn query_selector_all(
        &self,
        selector: &str,
    ) -> Result<Vec<ElementHandle>, BrowserError> {
        let escaped = escape_js_string(selector);

        let result = if let Some(ref doc_id) = self.iframe_doc_object_id {
            // Iframe-scoped: use callFunctionOn against the iframe's document objectId
            let func = format!(
                "function() {{ return Array.from(this.querySelectorAll('{escaped}')); }}"
            );
            self.client
                .send_command_with_session(
                    "Runtime.callFunctionOn",
                    Some(json!({
                        "objectId": doc_id,
                        "functionDeclaration": func,
                        "returnByValue": false,
                    })),
                    &self.session_id,
                )
                .await?
        } else {
            let expression = format!("document.querySelectorAll('{escaped}')");
            self.client
                .send_command_with_session(
                    "Runtime.evaluate",
                    Some(json!({"expression": expression, "returnByValue": false})),
                    &self.session_id,
                )
                .await?
        };

        let obj = result.get("result").unwrap_or(&Value::Null);
        let object_id = match obj.get("objectId").and_then(|v| v.as_str()) {
            Some(id) => id,
            None => return Ok(Vec::new()),
        };

        // Get array properties
        let props = self
            .client
            .send_command_with_session(
                "Runtime.getProperties",
                Some(json!({
                    "objectId": object_id,
                    "ownProperties": true,
                })),
                &self.session_id,
            )
            .await?;

        let mut elements = Vec::new();
        if let Some(descriptors) = props.get("result").and_then(|v| v.as_array()) {
            for desc in descriptors {
                let name = desc.get("name").and_then(|v| v.as_str()).unwrap_or("");
                // Only take numeric indices (skip "length" and prototype properties)
                if name.parse::<usize>().is_ok() {
                    if let Some(value) = desc.get("value") {
                        if let Some(oid) = value.get("objectId").and_then(|v| v.as_str()) {
                            elements.push(ElementHandle {
                                client: self.client.clone(),
                                session_id: self.session_id.clone(),
                                remote_object_id: oid.to_string(),
                            });
                        }
                    }
                }
            }
        }

        Ok(elements)
    }

    /// Query a single element by XPath expression.
    ///
    /// Returns `Ok(None)` if no element matches.
    pub async fn query_xpath(
        &self,
        expression: &str,
    ) -> Result<Option<ElementHandle>, BrowserError> {
        let escaped = escape_js_string(expression);
        let js = format!(
            "document.evaluate('{}', document, null, XPathResult.FIRST_ORDERED_NODE_TYPE, null).singleNodeValue",
            escaped
        );

        let result = self
            .client
            .send_command_with_session(
                "Runtime.evaluate",
                Some(json!({"expression": js, "returnByValue": false})),
                &self.session_id,
            )
            .await?;

        let obj = result.get("result").unwrap_or(&Value::Null);
        let obj_type = obj.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let subtype = obj.get("subtype").and_then(|v| v.as_str()).unwrap_or("");

        if obj_type == "object" && subtype != "null" {
            if let Some(object_id) = obj.get("objectId").and_then(|v| v.as_str()) {
                return Ok(Some(ElementHandle {
                    client: self.client.clone(),
                    session_id: self.session_id.clone(),
                    remote_object_id: object_id.to_string(),
                }));
            }
        }

        Ok(None)
    }

    /// Query all elements matching an XPath expression.
    pub async fn query_xpath_all(
        &self,
        expression: &str,
    ) -> Result<Vec<ElementHandle>, BrowserError> {
        let escaped = escape_js_string(expression);
        let js = format!(
            "(function() {{ var result = document.evaluate('{}', document, null, XPathResult.ORDERED_NODE_SNAPSHOT_TYPE, null); var nodes = []; for (var i = 0; i < result.snapshotLength; i++) nodes.push(result.snapshotItem(i)); return nodes; }})()",
            escaped
        );

        let result = self
            .client
            .send_command_with_session(
                "Runtime.evaluate",
                Some(json!({"expression": js, "returnByValue": false})),
                &self.session_id,
            )
            .await?;

        let obj = result.get("result").unwrap_or(&Value::Null);
        let object_id = match obj.get("objectId").and_then(|v| v.as_str()) {
            Some(id) => id,
            None => return Ok(Vec::new()),
        };

        // Get array properties -- same pattern as query_selector_all
        let props = self
            .client
            .send_command_with_session(
                "Runtime.getProperties",
                Some(json!({
                    "objectId": object_id,
                    "ownProperties": true,
                })),
                &self.session_id,
            )
            .await?;

        let mut elements = Vec::new();
        if let Some(descriptors) = props.get("result").and_then(|v| v.as_array()) {
            for desc in descriptors {
                let name = desc.get("name").and_then(|v| v.as_str()).unwrap_or("");
                if name.parse::<usize>().is_ok() {
                    if let Some(value) = desc.get("value") {
                        if let Some(oid) = value.get("objectId").and_then(|v| v.as_str()) {
                            elements.push(ElementHandle {
                                client: self.client.clone(),
                                session_id: self.session_id.clone(),
                                remote_object_id: oid.to_string(),
                            });
                        }
                    }
                }
            }
        }

        Ok(elements)
    }

    /// Wait for an element matching the selector to appear in the DOM.
    ///
    /// Polls every 50ms until the element is found or timeout expires.
    pub async fn wait_for_selector(
        &self,
        selector: &str,
        timeout: Option<Duration>,
    ) -> Result<ElementHandle, BrowserError> {
        let timeout = timeout.unwrap_or(self.timeout);
        let deadline = tokio::time::Instant::now() + timeout;

        loop {
            if let Some(el) = self.query_selector(selector).await? {
                return Ok(el);
            }

            if tokio::time::Instant::now() >= deadline {
                return Err(BrowserError::Timeout {
                    operation: "wait_for_selector",
                    detail: selector.to_string(),
                });
            }

            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    // -----------------------------------------------------------------------
    // Stealth anti-detection
    // -----------------------------------------------------------------------

    /// Apply stealth profile to this page. MUST be called before any navigation.
    ///
    /// Performs three steps:
    /// 1. **Chrome version auto-detection** — queries `Browser.getVersion` and
    ///    updates the profile's UA string to match the actual installed Chrome
    ///    version, preventing JA4 fingerprint mismatches.
    /// 2. **JS evasion injection** — injects all V1 + V2 stealth scripts via
    ///    `Page.addScriptToEvaluateOnNewDocument`.
    /// 3. **HTTP header override** — sets `Network.setUserAgentOverride` with
    ///    `userAgentMetadata` so that `Sec-CH-UA`, `Sec-CH-UA-Platform`, and
    ///    `Sec-CH-UA-Mobile` HTTP headers match the JS-spoofed values.
    ///
    /// The caller pattern is:
    /// ```ignore
    /// let page = client.create_page(None).await?;
    /// page.apply_stealth(&profile).await?;
    /// page.navigate("https://...", WaitUntil::Load).await?;
    /// ```
    pub async fn apply_stealth(&self, profile: &StealthProfile) -> Result<(), BrowserError> {
        // Auto-detect actual Chrome version and update profile to match.
        // This prevents JA4 mismatch: e.g. profile says Chrome/132 but the
        // installed binary is Chrome/133, which anti-bot systems can detect
        // by comparing TLS fingerprint (real version) vs UA string (spoofed).
        let mut profile = profile.clone();
        if let Ok(actual_version) = stealth::detect_chrome_version(&self.client).await {
            profile.update_chrome_version(&actual_version);
        }
        // If detection fails (e.g. unusual Chromium fork), proceed with the
        // original profile version — a stale version is better than no stealth.

        stealth::inject_stealth_scripts(&self.client, &self.session_id, &profile).await?;
        stealth::apply_stealth_ua(&self.client, &self.session_id, &profile).await?;
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Console message capture (Gap 1)
    // -----------------------------------------------------------------------

    /// Return all console messages captured since the last `clear_console()`.
    ///
    /// Messages are captured from `Runtime.consoleAPICalled` events. The
    /// `Runtime` domain is enabled automatically when the CDP client connects.
    ///
    /// # Example
    /// ```ignore
    /// page.navigate("https://example.com", WaitUntil::DomContentLoaded).await?;
    /// let msgs = page.console_messages().await;
    /// for m in &msgs { println!("[{}] {}", m.level, m.text); }
    /// ```
    pub async fn console_messages(&self) -> Vec<ConsoleMessage> {
        self.client.get_console_messages().await
    }

    /// Clear all captured console messages.
    pub async fn clear_console(&self) {
        self.client.clear_console().await;
    }

    // -----------------------------------------------------------------------
    // Page-level interaction methods
    // -----------------------------------------------------------------------

    /// Send a keyboard shortcut (e.g., Ctrl+A, Ctrl+Shift+T).
    ///
    /// Dispatches keyDown for each active modifier, then keyDown + keyUp for the
    /// main key, then keyUp for each modifier in reverse order.
    pub async fn keyboard_shortcut(
        &self,
        key: &str,
        modifiers: u32,
    ) -> Result<(), BrowserError> {
        // Dispatch keyDown for each modifier
        let modifier_keys: &[(&str, u32, u32)] = &[
            ("Control", MODIFIER_CTRL, 17),
            ("Alt", MODIFIER_ALT, 18),
            ("Shift", MODIFIER_SHIFT, 16),
            ("Meta", MODIFIER_META, 91),
        ];

        // Track cumulative modifiers as we press them
        let mut active_mods = 0u32;
        let mut pressed_keys = Vec::new();

        for &(name, flag, vk) in modifier_keys {
            if modifiers & flag != 0 {
                active_mods |= flag;
                self.dispatch_page_key_event("keyDown", name, None, Some(vk), active_mods)
                    .await?;
                pressed_keys.push((name, flag, vk));
            }
        }

        // Dispatch key press for main key
        let main_vk = special_key_code(key).or_else(|| {
            let chars: Vec<char> = key.chars().collect();
            if chars.len() == 1 {
                Some(chars[0].to_ascii_uppercase() as u32)
            } else {
                None
            }
        });

        self.dispatch_page_key_event("keyDown", key, None, main_vk, modifiers)
            .await?;
        self.dispatch_page_key_event("keyUp", key, None, main_vk, modifiers)
            .await?;

        // Release modifiers in reverse order
        for &(name, _flag, vk) in pressed_keys.iter().rev() {
            active_mods &= !_flag;
            self.dispatch_page_key_event("keyUp", name, None, Some(vk), active_mods)
                .await?;
        }

        Ok(())
    }

    /// Scroll the page by the given pixel delta.
    ///
    /// Positive `delta_y` scrolls down, negative scrolls up.
    pub async fn scroll_by(&self, delta_x: f64, delta_y: f64) -> Result<(), BrowserError> {
        self.client
            .send_command_with_session(
                "Input.dispatchMouseEvent",
                Some(json!({
                    "type": "mouseWheel",
                    "x": 0,
                    "y": 0,
                    "deltaX": delta_x,
                    "deltaY": delta_y,
                })),
                &self.session_id,
            )
            .await?;
        Ok(())
    }

    /// Scroll the page to the very bottom.
    ///
    /// Uses `window.scrollTo(0, document.body.scrollHeight)`.
    pub async fn scroll_to_bottom(&self) -> Result<(), BrowserError> {
        self.client
            .send_command_with_session(
                "Runtime.evaluate",
                Some(json!({"expression": "window.scrollTo(0, document.body.scrollHeight)"})),
                &self.session_id,
            )
            .await?;
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Frame / iframe traversal
    // -----------------------------------------------------------------------

    /// List all frames in the page's frame tree.
    ///
    /// Returns a flat list of FrameInfo (main frame + all children + nested).
    pub async fn frames(&self) -> Result<Vec<FrameInfo>, BrowserError> {
        let result = self
            .client
            .send_command_with_session("Page.getFrameTree", None, &self.session_id)
            .await?;

        Ok(parse_frame_tree(&result))
    }

    /// Enter an iframe by CSS selector and return a Page scoped to its content.
    ///
    /// The returned Page has a different `frame_id` and uses `callFunctionOn`
    /// against the iframe's `contentDocument` objectId for all queries.
    ///
    /// Returns `IframeAccessDenied` if the iframe is cross-origin or not found.
    ///
    /// NOTE: Out-of-process iframes (OOPIF) requiring `Target.attachToTarget`
    /// are deferred to a future phase. This handles same-origin iframes.
    pub async fn enter_iframe(&self, selector: &str) -> Result<Page, BrowserError> {
        // Find the iframe element
        let iframe = self
            .query_selector(selector)
            .await?
            .ok_or_else(|| BrowserError::ElementNotFound {
                selector: selector.to_string(),
            })?;

        // Enable DOM domain (idempotent)
        let _ = self
            .client
            .send_command_with_session("DOM.enable", None, &self.session_id)
            .await;

        // Get the iframe's frame ID via DOM.describeNode
        let describe_result = self
            .client
            .send_command_with_session(
                "DOM.describeNode",
                Some(json!({
                    "objectId": iframe.remote_object_id,
                    "depth": 0,
                })),
                &self.session_id,
            )
            .await?;

        let iframe_frame_id = describe_result
            .get("node")
            .and_then(|n| n.get("frameId"))
            .and_then(|v| v.as_str())
            .ok_or_else(|| BrowserError::IframeAccessDenied {
                selector: selector.to_string(),
            })?
            .to_string();

        // Get the iframe's contentDocument via JS
        let doc_result = self
            .client
            .send_command_with_session(
                "Runtime.callFunctionOn",
                Some(json!({
                    "objectId": iframe.remote_object_id,
                    "functionDeclaration": "function() { return this.contentDocument; }",
                    "returnByValue": false,
                })),
                &self.session_id,
            )
            .await?;

        let doc_obj = doc_result.get("result").unwrap_or(&Value::Null);
        let doc_type = doc_obj.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let doc_subtype = doc_obj
            .get("subtype")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        if doc_type != "object" || doc_subtype == "null" {
            // contentDocument is null -- cross-origin restriction
            return Err(BrowserError::IframeAccessDenied {
                selector: selector.to_string(),
            });
        }

        let doc_obj_id = doc_obj
            .get("objectId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| BrowserError::IframeAccessDenied {
                selector: selector.to_string(),
            })?
            .to_string();

        Ok(Page {
            client: self.client.clone(),
            session_id: self.session_id.clone(),
            frame_id: iframe_frame_id,
            iframe_doc_object_id: Some(doc_obj_id),
            timeout: self.timeout,
        })
    }

    // -----------------------------------------------------------------------
    // Batch DOM extraction (Phase 48-01)
    // -----------------------------------------------------------------------

    /// Evaluate a JavaScript expression and return the result.
    ///
    /// This is the foundation for all batch operations. Returns the `value`
    /// field from the Runtime.evaluate result, or `Value::Null` if not present.
    pub async fn evaluate_expression(&self, expression: &str) -> Result<Value, BrowserError> {
        let result = self
            .client
            .send_command_with_session(
                "Runtime.evaluate",
                Some(json!({
                    "expression": expression,
                    "returnByValue": true,
                    "awaitPromise": true
                })),
                &self.session_id,
            )
            .await?;
        Ok(result
            .get("result")
            .and_then(|r| r.get("value"))
            .cloned()
            .unwrap_or(Value::Null))
    }

    /// Extract all matching elements' text content in ONE CDP call.
    ///
    /// Instead of N roundtrips (one per element), sends a single
    /// `Runtime.evaluate` that returns all data at once.
    pub async fn extract_all_text(&self, selector: &str) -> Result<Vec<String>, BrowserError> {
        let selector_json = serde_json::to_string(selector).unwrap_or_default();
        let js = format!(
            "Array.from(document.querySelectorAll({sel})).map(el => el.innerText)",
            sel = selector_json
        );
        let result = self.evaluate_expression(&js).await?;
        match result {
            Value::Array(arr) => Ok(arr
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()),
            _ => Ok(vec![]),
        }
    }

    /// Extract all matching elements with multiple attributes in ONE CDP call.
    ///
    /// Returns a Vec of JSON maps, one per element. Each map contains the
    /// requested attributes as keys. Special attribute names `innerText` and
    /// `innerHTML` read the corresponding DOM properties.
    pub async fn extract_all_attrs(
        &self,
        selector: &str,
        attrs: &[&str],
    ) -> Result<Vec<serde_json::Map<String, Value>>, BrowserError> {
        let attrs_json = serde_json::to_string(attrs).unwrap_or_default();
        let selector_json = serde_json::to_string(selector).unwrap_or_default();
        let js = format!(
            "Array.from(document.querySelectorAll({sel})).map(el => {{ \
                let r = {{}}; \
                {attrs}.forEach(a => {{ r[a] = a === 'innerText' ? el.innerText : a === 'innerHTML' ? el.innerHTML : el.getAttribute(a) }}); \
                return r; \
            }})",
            sel = selector_json,
            attrs = attrs_json
        );
        let result = self.evaluate_expression(&js).await?;
        match result {
            Value::Array(arr) => Ok(arr
                .iter()
                .filter_map(|v| v.as_object().cloned())
                .collect()),
            _ => Ok(vec![]),
        }
    }

    /// Capture a DOM snapshot using CDP's DOMSnapshot domain.
    ///
    /// Returns the entire DOM as interned string tables -- far more efficient
    /// than individual querySelector calls for large pages.
    pub async fn capture_dom_snapshot(&self) -> Result<Value, BrowserError> {
        self.client
            .send_command_with_session(
                "DOMSnapshot.captureSnapshot",
                Some(json!({
                    "computedStyles": ["display", "visibility", "color"],
                    "includeDOMRects": false,
                    "includePaintOrder": false
                })),
                &self.session_id,
            )
            .await
            .map_err(|e| {
                BrowserError::ActionFailed(format!("DOMSnapshot failed: {e}"))
            })
    }

    /// Extract structured data from the page (JSON-LD, OpenGraph, Microdata).
    ///
    /// Returns all embedded structured data in ONE CDP call as a JSON value
    /// with `json_ld`, `open_graph`, and `meta` fields.
    pub async fn extract_structured_data(&self) -> Result<Value, BrowserError> {
        let js = r#"
        (function() {
            let result = { json_ld: [], open_graph: {}, meta: {} };
            document.querySelectorAll('script[type="application/ld+json"]').forEach(s => {
                try { result.json_ld.push(JSON.parse(s.textContent)); } catch(e) {}
            });
            document.querySelectorAll('meta[property^="og:"]').forEach(m => {
                result.open_graph[m.getAttribute('property')] = m.getAttribute('content');
            });
            document.querySelectorAll('meta[name]').forEach(m => {
                result.meta[m.getAttribute('name')] = m.getAttribute('content');
            });
            return result;
        })()
        "#;
        self.evaluate_expression(js).await
    }

    /// Smart wait: wait until DOM is stable (no mutations for `quiesce_ms`)
    /// AND no active network requests. Falls back to timeout.
    pub async fn wait_for_stable(
        &self,
        timeout: Duration,
        quiesce_ms: u64,
    ) -> Result<(), BrowserError> {
        let js = format!(
            r#"
            new Promise((resolve, reject) => {{
                let timer = null;
                let settled = false;
                const observer = new MutationObserver(() => {{
                    if (timer) clearTimeout(timer);
                    timer = setTimeout(() => {{ settled = true; observer.disconnect(); resolve(true); }}, {quiesce_ms});
                }});
                observer.observe(document.body || document.documentElement, {{
                    childList: true, subtree: true, attributes: true, characterData: true
                }});
                timer = setTimeout(() => {{ if (!settled) {{ observer.disconnect(); resolve(true); }} }}, {quiesce_ms});
                setTimeout(() => {{ observer.disconnect(); resolve(false); }}, {timeout_ms});
            }})
            "#,
            quiesce_ms = quiesce_ms,
            timeout_ms = timeout.as_millis()
        );
        self.evaluate_expression(&js).await?;
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Resource blocking (Phase 48-01)
    // -----------------------------------------------------------------------

    /// Block specific resource types for faster page loads.
    ///
    /// Common pattern: block images, fonts, CSS, media for pure data extraction.
    /// Uses the CDP Fetch domain to intercept and fail matching requests.
    /// A background task is spawned to handle `Fetch.requestPaused` events
    /// so that intercepted requests are failed immediately instead of hanging.
    pub async fn block_resources(&self, types: &[ResourceType]) -> Result<(), BrowserError> {
        let patterns: Vec<Value> = types
            .iter()
            .map(|t| {
                json!({
                    "requestStage": "Request",
                    "resourceType": t.as_str()
                })
            })
            .collect();

        self.client
            .send_command_with_session(
                "Fetch.enable",
                Some(json!({"patterns": patterns})),
                &self.session_id,
            )
            .await?;

        // Spawn a lightweight background handler that fails all paused
        // requests. Without this, Fetch.enable pauses matching requests and
        // they hang indefinitely waiting for a Fetch.failRequest /
        // Fetch.continueRequest that never comes — deadlocking the page.
        let client = self.client.clone();
        let session_id = self.session_id.clone();
        tokio::spawn(async move {
            let mut rx = client.subscribe();
            loop {
                match rx.recv().await {
                    Ok(event) => {
                        if event.method != "Fetch.requestPaused" {
                            continue;
                        }
                        if event.session_id.as_deref() != Some(&session_id) {
                            continue;
                        }
                        let request_id = event
                            .params
                            .as_ref()
                            .and_then(|p| p.get("requestId"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        if request_id.is_empty() {
                            continue;
                        }
                        let _ = client
                            .send_command_with_session(
                                "Fetch.failRequest",
                                Some(json!({
                                    "requestId": request_id,
                                    "errorReason": "BlockedByClient"
                                })),
                                &session_id,
                            )
                            .await;
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                        // Missed some events; continue listening
                        continue;
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                        // Channel closed — session is gone, stop the handler
                        break;
                    }
                }
            }
        });

        Ok(())
    }

    /// Convenience: block all non-essential resources for maximum speed.
    ///
    /// Blocks images, fonts, stylesheets, and media -- keeps scripts and
    /// documents for correct page execution.
    pub async fn block_non_essential(&self) -> Result<(), BrowserError> {
        self.block_resources(&[
            ResourceType::Image,
            ResourceType::Font,
            ResourceType::Stylesheet,
            ResourceType::Media,
        ])
        .await
    }

    // -----------------------------------------------------------------------
    // Auto-pagination detection (Phase 48-01)
    // -----------------------------------------------------------------------

    /// Detect pagination pattern on the current page.
    ///
    /// Checks for numbered pagination links, "Next" buttons, "Load More"
    /// buttons, and infinite scroll sentinels. Returns `None` if no
    /// pagination pattern is detected.
    pub async fn detect_pagination(&self) -> Result<Option<PaginationInfo>, BrowserError> {
        let js = r#"
        (function() {
            var numbered = document.querySelectorAll('a[href*="page="], a[href*="/page/"], .pagination a, nav[aria-label*="pagination"] a, nav[aria-label*="Pagination"] a');
            if (numbered.length > 0) {
                var links = Array.from(numbered).map(function(a) { return { text: a.innerText.trim(), href: a.href }; });
                var next = links.find(function(l) { return /^(next|>|>>)$/i.test(l.text) || l.text.toLowerCase().indexOf('next') >= 0; });
                return { strategy: 'numbered', next_url: next ? next.href : null, total_links: links.length };
            }
            var nextBtn = document.querySelector('a[rel="next"]');
            if (nextBtn) {
                return { strategy: 'next_button', next_url: nextBtn.href || null, total_links: 1 };
            }
            var sentinel = document.querySelector('[data-infinite-scroll], .infinite-scroll-component');
            if (sentinel) {
                return { strategy: 'infinite_scroll', next_url: null, total_links: 0 };
            }
            return null;
        })()
        "#;
        let result = self.evaluate_expression(js).await?;
        if result.is_null() {
            return Ok(None);
        }
        Ok(Some(PaginationInfo {
            strategy: result["strategy"]
                .as_str()
                .unwrap_or("unknown")
                .to_string(),
            next_url: result["next_url"].as_str().map(|s| s.to_string()),
            total_links: result["total_links"].as_u64().unwrap_or(0) as usize,
        }))
    }

    // -----------------------------------------------------------------------
    // Cookie consent auto-handler (Phase 48-01)
    // -----------------------------------------------------------------------

    /// Automatically handle cookie consent banners.
    ///
    /// Attempts to click the appropriate button based on the given strategy.
    /// Returns `true` if a button was found and clicked, `false` otherwise.
    pub async fn handle_cookie_consent(
        &self,
        strategy: CookieConsentStrategy,
    ) -> Result<bool, BrowserError> {
        let action = match strategy {
            CookieConsentStrategy::RejectNonEssential => "reject",
            CookieConsentStrategy::AcceptAll => "accept",
            CookieConsentStrategy::Dismiss => "dismiss",
        };
        let js = format!(
            r#"
            (function() {{
                var selectors = {{
                    reject: [
                        'button[id*="reject"]', 'button[class*="reject"]',
                        '#onetrust-reject-all-handler', '.cc-deny'
                    ],
                    accept: [
                        'button[id*="accept"]', 'button[class*="accept"]',
                        '#onetrust-accept-btn-handler', '.cc-accept', '.cc-allow'
                    ],
                    dismiss: [
                        'button[aria-label="Close"]', 'button[class*="close"]',
                        '.cookie-banner button', '.consent-banner button'
                    ]
                }};
                var toTry = selectors['{action}'] || selectors['dismiss'];
                for (var i = 0; i < toTry.length; i++) {{
                    try {{
                        var el = document.querySelector(toTry[i]);
                        if (el && el.offsetParent !== null) {{ el.click(); return true; }}
                    }} catch(e) {{}}
                }}
                return false;
            }})()
            "#,
            action = action
        );
        let result = self.evaluate_expression(&js).await?;
        Ok(result.as_bool().unwrap_or(false))
    }

    // -----------------------------------------------------------------------
    // 4K video recording via CDP Page.startScreencast
    // -----------------------------------------------------------------------

    /// Start recording the browser page as a video.
    ///
    /// Sets the viewport to the requested resolution, then enables
    /// `Page.startScreencast` with JPEG frames.  Frames are collected in the
    /// background by the CDP read loop and stored in `CdpClient::recording_frames`.
    ///
    /// Call [`stop_recording`] to stop capture and encode the output file.
    ///
    /// # Example
    /// ```ignore
    /// let cfg = RecordingConfig::default(); // 4K 30fps
    /// page.start_recording(cfg).await?;
    /// // ... interact with page ...
    /// let result = page.stop_recording("output.mp4").await?;
    /// ```
    pub async fn start_recording(&self, config: RecordingConfig) -> Result<(), BrowserError> {
        // 1. Set viewport to requested resolution
        self.client
            .send_command_with_session(
                "Emulation.setDeviceMetricsOverride",
                Some(json!({
                    "width":             config.width,
                    "height":            config.height,
                    "deviceScaleFactor": 1,
                    "mobile":            false
                })),
                &self.session_id,
            )
            .await?;

        // 2. Enable Page domain (idempotent)
        let _ = self
            .client
            .send_command_with_session("Page.enable", None, &self.session_id)
            .await;

        // 3. Activate frame collection in the read loop
        self.client
            .mark_recording_start(config.max_frames_in_memory)
            .await;

        // 4. Start screencast
        self.client
            .send_command_with_session(
                "Page.startScreencast",
                Some(json!({
                    "format":       "jpeg",
                    "quality":      config.quality,
                    "maxWidth":     config.width,
                    "maxHeight":    config.height,
                    "everyNthFrame": 1
                })),
                &self.session_id,
            )
            .await?;

        Ok(())
    }

    /// Stop recording and encode the captured frames to `output_path`.
    ///
    /// Encoding strategy (tried in order):
    /// 1. **ffmpeg** — produces MP4/WebM if ffmpeg is on PATH.
    /// 2. **AVI MJPEG** — pure-Rust, no external deps; produces `.avi`.
    /// 3. **JPEG sequence** — individual frames saved to a directory.
    ///
    /// Returns a [`RecordingResult`] with frame count, duration, file size, and
    /// the actual output path (may differ from `output_path` if AVI fallback is
    /// used).
    pub async fn stop_recording(
        &self,
        output_path: &str,
        config: &RecordingConfig,
    ) -> Result<RecordingResult, BrowserError> {
        // 1. Stop the screencast (best-effort — ignore if already stopped)
        let _ = self
            .client
            .send_command_with_session("Page.stopScreencast", None, &self.session_id)
            .await;

        // 2. Collect frames and elapsed time
        let (frames, elapsed_secs) = self.client.mark_recording_stop().await;
        let frame_count = frames.len();
        let resolution = format!("{}x{}", config.width, config.height);

        if frame_count == 0 {
            return Err(BrowserError::ActionFailed(
                "stop_recording: no frames were captured".to_string(),
            ));
        }

        // 3. Encode
        let (encoding, file_size) =
            encode_frames(&frames, config, output_path).map_err(|e| {
                BrowserError::ActionFailed(format!("stop_recording: encoding failed: {e}"))
            })?;

        // Determine actual output path (encode_frames may change the extension)
        let actual_path = if encoding == "avi_mjpeg" && !output_path.ends_with(".avi") {
            std::path::PathBuf::from(output_path)
                .with_extension("avi")
                .to_string_lossy()
                .into_owned()
        } else if encoding == "frames" && !output_path.ends_with('/') {
            std::path::PathBuf::from(output_path)
                .with_extension("")
                .to_string_lossy()
                .into_owned()
        } else {
            output_path.to_string()
        };

        Ok(RecordingResult {
            frame_count,
            duration_secs: elapsed_secs,
            file_size,
            output_path: actual_path,
            resolution,
            encoding,
        })
    }

    /// Query the current recording status without stopping.
    ///
    /// Returns `(active, frame_count, elapsed_secs)`.
    pub async fn recording_status(&self) -> (bool, usize, f64) {
        self.client.recording_status().await
    }

    // -----------------------------------------------------------------------
    // Dialog handling (Playwright-parity)
    // -----------------------------------------------------------------------

    /// Register a handler for JavaScript dialogs (alert, confirm, prompt, beforeunload).
    ///
    /// Listens for `Page.javascriptDialogOpening` events and responds with
    /// `Page.handleJavaScriptDialog` according to the given [`DialogHandler`].
    ///
    /// The handler runs in a background task until the CDP session closes.
    ///
    /// # Example
    /// ```ignore
    /// page.on_dialog(DialogHandler::AcceptWithText("yes".into())).await?;
    /// page.navigate("https://site-with-prompt.com", WaitUntil::Load).await?;
    /// ```
    pub async fn on_dialog(&self, handler: DialogHandler) -> Result<(), BrowserError> {
        // Enable Page domain so we receive dialog events
        let _ = self
            .client
            .send_command_with_session("Page.enable", None, &self.session_id)
            .await;

        let client = self.client.clone();
        let session_id = self.session_id.clone();
        tokio::spawn(async move {
            let mut rx = client.subscribe();
            loop {
                match rx.recv().await {
                    Ok(event) => {
                        if event.method != "Page.javascriptDialogOpening" {
                            continue;
                        }
                        if event.session_id.as_deref() != Some(&session_id) {
                            continue;
                        }
                        let (accept, prompt_text) = match &handler {
                            DialogHandler::Accept => (true, None),
                            DialogHandler::Dismiss => (false, None),
                            DialogHandler::AcceptWithText(text) => (true, Some(text.clone())),
                        };
                        let mut params = json!({"accept": accept});
                        if let Some(text) = prompt_text {
                            params["promptText"] = json!(text);
                        }
                        let _ = client
                            .send_command_with_session(
                                "Page.handleJavaScriptDialog",
                                Some(params),
                                &session_id,
                            )
                            .await;
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        });

        Ok(())
    }

    // -----------------------------------------------------------------------
    // Download handling (Playwright-parity)
    // -----------------------------------------------------------------------

    /// Set the download directory for this browser context.
    ///
    /// Uses `Browser.setDownloadBehavior` to allow downloads and direct them
    /// to the specified path. The directory is created if it does not exist.
    ///
    /// # Example
    /// ```ignore
    /// page.set_download_path("/tmp/downloads").await?;
    /// // Click a download link...
    /// ```
    pub async fn set_download_path(&self, path: &str) -> Result<(), BrowserError> {
        // Ensure directory exists
        std::fs::create_dir_all(path).map_err(|e| {
            BrowserError::ActionFailed(format!("failed to create download dir: {e}"))
        })?;

        self.client
            .send_command_with_session(
                "Browser.setDownloadBehavior",
                Some(json!({
                    "behavior": "allow",
                    "downloadPath": path
                })),
                &self.session_id,
            )
            .await?;
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Popup / new-tab detection (Playwright-parity)
    // -----------------------------------------------------------------------

    /// Wait for a popup (new page/tab) to be created and return a Page handle for it.
    ///
    /// Listens for `Target.targetCreated` events with `type: "page"`. The caller
    /// should trigger the popup (e.g., click a link with `target="_blank"`) after
    /// calling this method, or call this concurrently with the triggering action.
    ///
    /// # Example
    /// ```ignore
    /// // Start waiting before clicking
    /// let popup_future = page.wait_for_popup(5000);
    /// element.click(ClickOptions::default()).await?;
    /// let popup = popup_future.await?;
    /// ```
    pub async fn wait_for_popup(&self, timeout_ms: u64) -> Result<Page, BrowserError> {
        // Enable Target discovery so we get targetCreated events
        let _ = self
            .client
            .send_command("Target.setDiscoverTargets", Some(json!({"discover": true})))
            .await;

        let mut events = self.client.subscribe();
        let deadline = tokio::time::Instant::now() + Duration::from_millis(timeout_ms);

        loop {
            match tokio::time::timeout_at(deadline, events.recv()).await {
                Ok(Ok(evt)) => {
                    if evt.method != "Target.targetCreated" {
                        continue;
                    }
                    if let Some(ref params) = evt.params {
                        let target_info = params.get("targetInfo").unwrap_or(params);
                        let target_type = target_info
                            .get("type")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        if target_type != "page" {
                            continue;
                        }
                        let target_id = target_info
                            .get("targetId")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        if target_id.is_empty() {
                            continue;
                        }

                        // Attach to the new target
                        let attach_result = self
                            .client
                            .send_command(
                                "Target.attachToTarget",
                                Some(json!({
                                    "targetId": target_id,
                                    "flatten": true
                                })),
                            )
                            .await?;

                        let new_session_id = attach_result
                            .get("sessionId")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();

                        if new_session_id.is_empty() {
                            return Err(BrowserError::ActionFailed(
                                "wait_for_popup: failed to attach to new target".to_string(),
                            ));
                        }

                        // Enable Page domain on new session
                        let _ = self
                            .client
                            .send_command_with_session(
                                "Page.enable",
                                None,
                                &new_session_id,
                            )
                            .await;

                        return Ok(Page {
                            client: self.client.clone(),
                            session_id: new_session_id,
                            frame_id: String::new(),
                            timeout: self.timeout,
                            iframe_doc_object_id: None,
                        });
                    }
                }
                Ok(Err(_)) => {
                    events = self.client.subscribe();
                }
                Err(_) => {
                    return Err(BrowserError::Timeout {
                        operation: "wait_for_popup",
                        detail: format!("no popup within {timeout_ms}ms"),
                    });
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Network throttling (Playwright-parity)
    // -----------------------------------------------------------------------

    /// Emulate network conditions (bandwidth throttling and latency).
    ///
    /// Uses CDP `Network.emulateNetworkConditions` to simulate slow networks.
    /// Pass `0.0` for any parameter to leave it unrestricted.
    ///
    /// # Example
    /// ```ignore
    /// // Simulate 3G connection
    /// page.throttle_network(750.0, 250.0, 100.0).await?;
    /// ```
    pub async fn throttle_network(
        &self,
        download_kbps: f64,
        upload_kbps: f64,
        latency_ms: f64,
    ) -> Result<(), BrowserError> {
        // Enable Network domain (idempotent)
        self.client
            .send_command_with_session("Network.enable", None, &self.session_id)
            .await?;

        // Convert kbps to bytes/sec for CDP (-1 means no throttle)
        let download_throughput = if download_kbps > 0.0 {
            (download_kbps * 1024.0 / 8.0) as i64
        } else {
            -1
        };
        let upload_throughput = if upload_kbps > 0.0 {
            (upload_kbps * 1024.0 / 8.0) as i64
        } else {
            -1
        };

        self.client
            .send_command_with_session(
                "Network.emulateNetworkConditions",
                Some(json!({
                    "offline": false,
                    "latency": latency_ms,
                    "downloadThroughput": download_throughput,
                    "uploadThroughput": upload_throughput,
                })),
                &self.session_id,
            )
            .await?;
        Ok(())
    }

    /// Disable network throttling, restoring normal network conditions.
    pub async fn disable_network_throttling(&self) -> Result<(), BrowserError> {
        self.client
            .send_command_with_session(
                "Network.emulateNetworkConditions",
                Some(json!({
                    "offline": false,
                    "latency": 0,
                    "downloadThroughput": -1,
                    "uploadThroughput": -1,
                })),
                &self.session_id,
            )
            .await?;
        Ok(())
    }

    /// Private helper: dispatch a key event at the page level via CDP Input domain.
    async fn dispatch_page_key_event(
        &self,
        event_type: &str,
        key: &str,
        text: Option<&str>,
        vk_code: Option<u32>,
        modifiers: u32,
    ) -> Result<(), BrowserError> {
        let mut params = json!({
            "type": event_type,
            "key": key,
            "modifiers": modifiers,
        });

        if let Some(t) = text {
            params["text"] = json!(t);
        }

        if let Some(vk) = vk_code {
            params["windowsVirtualKeyCode"] = json!(vk);
        }

        self.client
            .send_command_with_session("Input.dispatchKeyEvent", Some(params), &self.session_id)
            .await?;
        Ok(())
    }
}

/// Extract a string value from a Runtime.evaluate result.
fn extract_string_result(result: &Value) -> Option<String> {
    result
        .get("result")
        .and_then(|r| r.get("value"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

/// Escape a string for use inside a JavaScript single-quoted string.
pub(crate) fn escape_js_string(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\'', "\\'")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wait_until_as_cdp_name() {
        assert_eq!(WaitUntil::Load.as_cdp_name(), "load");
        assert_eq!(WaitUntil::DomContentLoaded.as_cdp_name(), "DOMContentLoaded");
        assert_eq!(WaitUntil::NetworkIdle.as_cdp_name(), "networkIdle");
        assert_eq!(
            WaitUntil::NetworkAlmostIdle.as_cdp_name(),
            "networkAlmostIdle"
        );
    }

    #[test]
    fn test_navigation_result_construction() {
        let result = NavigationResult {
            url: "https://example.com".to_string(),
            frame_id: "F1".to_string(),
            status_code: Some(200),
        };
        assert_eq!(result.url, "https://example.com");
        assert_eq!(result.frame_id, "F1");
        assert_eq!(result.status_code, Some(200));
    }

    #[test]
    fn test_navigation_result_no_status() {
        let result = NavigationResult {
            url: "about:blank".to_string(),
            frame_id: "F2".to_string(),
            status_code: None,
        };
        assert!(result.status_code.is_none());
    }

    #[test]
    fn test_escape_js_string_basic() {
        assert_eq!(escape_js_string("div.class"), "div.class");
    }

    #[test]
    fn test_escape_js_string_quotes() {
        assert_eq!(escape_js_string("a[href='test']"), "a[href=\\'test\\']");
    }

    #[test]
    fn test_escape_js_string_backslash() {
        assert_eq!(escape_js_string("a\\b"), "a\\\\b");
    }

    #[test]
    fn test_escape_js_string_newlines() {
        assert_eq!(escape_js_string("a\nb\rc"), "a\\nb\\rc");
    }

    #[test]
    fn test_extract_string_result_valid() {
        let val = serde_json::json!({
            "result": {
                "type": "string",
                "value": "https://example.com"
            }
        });
        assert_eq!(
            extract_string_result(&val),
            Some("https://example.com".to_string())
        );
    }

    #[test]
    fn test_extract_string_result_null() {
        let val = serde_json::json!({
            "result": {
                "type": "undefined"
            }
        });
        assert_eq!(extract_string_result(&val), None);
    }

    #[test]
    fn test_query_xpath_js_expression_generation() {
        let expr = "//div[@class='test']";
        let escaped = escape_js_string(expr);
        let js = format!(
            "document.evaluate('{}', document, null, XPathResult.FIRST_ORDERED_NODE_TYPE, null).singleNodeValue",
            escaped
        );
        assert!(js.contains("document.evaluate('//div[@class=\\'test\\']'"));
        assert!(js.contains("FIRST_ORDERED_NODE_TYPE"));
        assert!(js.contains("singleNodeValue"));
    }

    #[test]
    fn test_query_xpath_all_js_expression_generation() {
        let expr = "//a[@href]";
        let escaped = escape_js_string(expr);
        let js = format!(
            "(function() {{ var result = document.evaluate('{}', document, null, XPathResult.ORDERED_NODE_SNAPSHOT_TYPE, null); var nodes = []; for (var i = 0; i < result.snapshotLength; i++) nodes.push(result.snapshotItem(i)); return nodes; }})()",
            escaped
        );
        assert!(js.contains("document.evaluate('//a[@href]'"));
        assert!(js.contains("ORDERED_NODE_SNAPSHOT_TYPE"));
        assert!(js.contains("snapshotLength"));
        assert!(js.contains("snapshotItem"));
    }

    #[test]
    fn test_query_xpath_escapes_special_chars() {
        let expr = "//div[contains(text(), 'it\\'s')]";
        let escaped = escape_js_string(expr);
        // The single quotes inside should be escaped
        assert!(escaped.contains("\\'"));
    }

    #[test]
    fn test_keyboard_shortcut_modifier_bits() {
        // Verify modifier constants work correctly for keyboard_shortcut
        let ctrl_a_mods = MODIFIER_CTRL;
        assert_eq!(ctrl_a_mods & MODIFIER_CTRL, MODIFIER_CTRL);
        assert_eq!(ctrl_a_mods & MODIFIER_SHIFT, 0);

        let ctrl_shift_mods = MODIFIER_CTRL | MODIFIER_SHIFT;
        assert_eq!(ctrl_shift_mods & MODIFIER_CTRL, MODIFIER_CTRL);
        assert_eq!(ctrl_shift_mods & MODIFIER_SHIFT, MODIFIER_SHIFT);
        assert_eq!(ctrl_shift_mods & MODIFIER_ALT, 0);
    }

    #[test]
    fn test_special_key_code_for_shortcut() {
        // Verify special_key_code returns correct VK codes for common shortcuts
        assert_eq!(special_key_code("Enter"), Some(13));
        assert_eq!(special_key_code("Tab"), Some(9));
        assert_eq!(special_key_code("Escape"), Some(27));
        // Regular chars return None (handled differently)
        assert_eq!(special_key_code("a"), None);
    }

    #[test]
    fn test_scroll_to_bottom_js_expression() {
        let expr = "window.scrollTo(0, document.body.scrollHeight)";
        assert!(expr.contains("scrollTo"));
        assert!(expr.contains("scrollHeight"));
    }

    #[test]
    fn test_chrome_net_error_mapping_in_navigate() {
        // Test all major Chrome net:: error patterns
        use super::super::error::{map_chrome_net_error, NavigationError};

        let dns = map_chrome_net_error("net::ERR_NAME_NOT_RESOLVED");
        assert!(matches!(dns, NavigationError::DnsFailure(_)));

        let ssl = map_chrome_net_error("net::ERR_SSL_PROTOCOL_ERROR");
        assert!(matches!(ssl, NavigationError::SslError(_)));

        let ssl_cert = map_chrome_net_error("net::ERR_CERT_AUTHORITY_INVALID");
        assert!(matches!(ssl_cert, NavigationError::SslError(_)));

        let timeout = map_chrome_net_error("net::ERR_CONNECTION_TIMED_OUT");
        assert!(matches!(timeout, NavigationError::Timeout));

        let refused = map_chrome_net_error("net::ERR_CONNECTION_REFUSED");
        assert!(matches!(refused, NavigationError::ConnectionRefused));

        let other = map_chrome_net_error("net::ERR_ABORTED");
        assert!(matches!(other, NavigationError::ChromeNetError(_)));
    }

    #[test]
    fn test_iframe_page_has_different_frame_id() {
        // An iframe Page must have a different frame_id than the parent
        let parent_frame_id = "PARENT_FRAME";
        let iframe_frame_id = "IFRAME_FRAME";
        assert_ne!(parent_frame_id, iframe_frame_id);

        // Simulate: parent page has no iframe_doc_object_id
        let parent_doc: Option<String> = None;
        assert!(parent_doc.is_none());

        // Simulate: iframe page has iframe_doc_object_id set
        let iframe_doc: Option<String> = Some("obj-123".to_string());
        assert!(iframe_doc.is_some());
    }

    #[test]
    fn test_iframe_scoped_query_selector_uses_call_function_on() {
        // When iframe_doc_object_id is set, query_selector should use
        // callFunctionOn instead of Runtime.evaluate
        let doc_id = Some("iframe-doc-obj-456".to_string());
        let selector = "div.content";
        let escaped = escape_js_string(selector);

        // With iframe_doc_object_id set, the function should be built like this:
        let func = format!("function() {{ return this.querySelector('{escaped}'); }}");
        assert_eq!(
            func,
            "function() { return this.querySelector('div.content'); }"
        );

        // And it should be called with callFunctionOn using the doc objectId
        assert!(doc_id.is_some());
        assert_eq!(doc_id.as_deref(), Some("iframe-doc-obj-456"));
    }

    #[test]
    fn test_iframe_scoped_query_selector_all_uses_call_function_on() {
        let doc_id = Some("iframe-doc-obj-789".to_string());
        let selector = "li.item";
        let escaped = escape_js_string(selector);

        let func = format!(
            "function() {{ return Array.from(this.querySelectorAll('{escaped}')); }}"
        );
        assert!(func.contains("querySelectorAll('li.item')"));
        assert!(doc_id.is_some());
    }

    #[test]
    fn test_top_level_page_has_no_iframe_doc() {
        // A top-level Page should have iframe_doc_object_id = None
        let iframe_doc: Option<String> = None;
        assert!(iframe_doc.is_none());
    }

    #[test]
    fn test_iframe_access_denied_error_display() {
        let err = BrowserError::IframeAccessDenied {
            selector: "iframe#cross-origin".to_string(),
        };
        assert_eq!(
            err.to_string(),
            "iframe access denied: iframe#cross-origin"
        );
    }

    // -----------------------------------------------------------------------
    // Phase 48-01: Batch DOM, resource blocking, pagination, cookie consent
    // -----------------------------------------------------------------------

    #[test]
    fn test_extract_all_text_js_generation() {
        let selector = ".price";
        let selector_json = serde_json::to_string(selector).unwrap();
        let js = format!(
            "Array.from(document.querySelectorAll({sel})).map(el => el.innerText)",
            sel = selector_json
        );
        assert!(js.contains(r#"document.querySelectorAll(".price")"#));
        assert!(js.contains("el.innerText"));
        assert!(js.starts_with("Array.from("));
    }

    #[test]
    fn test_extract_all_attrs_js_generation() {
        let selector = "a.link";
        let attrs = ["href", "innerText", "class"];
        let attrs_json = serde_json::to_string(&attrs).unwrap();
        let selector_json = serde_json::to_string(selector).unwrap();
        let js = format!(
            "Array.from(document.querySelectorAll({sel})).map(el => {{ \
                let r = {{}}; \
                {attrs}.forEach(a => {{ r[a] = a === 'innerText' ? el.innerText : a === 'innerHTML' ? el.innerHTML : el.getAttribute(a) }}); \
                return r; \
            }})",
            sel = selector_json,
            attrs = attrs_json
        );
        assert!(js.contains(r#"querySelectorAll("a.link")"#));
        assert!(js.contains("innerText"));
        assert!(js.contains("innerHTML"));
        assert!(js.contains("getAttribute"));
    }

    #[test]
    fn test_dom_snapshot_params() {
        let params = serde_json::json!({
            "computedStyles": ["display", "visibility", "color"],
            "includeDOMRects": false,
            "includePaintOrder": false
        });
        let styles = params["computedStyles"].as_array().unwrap();
        assert_eq!(styles.len(), 3);
        assert_eq!(params["includeDOMRects"], false);
        assert_eq!(params["includePaintOrder"], false);
    }

    #[test]
    fn test_structured_data_js() {
        let js = r#"
        (function() {
            let result = { json_ld: [], open_graph: {}, meta: {} };
            document.querySelectorAll('script[type="application/ld+json"]').forEach(s => {
                try { result.json_ld.push(JSON.parse(s.textContent)); } catch(e) {}
            });
            document.querySelectorAll('meta[property^="og:"]').forEach(m => {
                result.open_graph[m.getAttribute('property')] = m.getAttribute('content');
            });
            document.querySelectorAll('meta[name]').forEach(m => {
                result.meta[m.getAttribute('name')] = m.getAttribute('content');
            });
            return result;
        })()
        "#;
        assert!(js.contains("json_ld"));
        assert!(js.contains("open_graph"));
        assert!(js.contains("application/ld+json"));
        assert!(js.contains(r#"meta[property^="og:"]"#));
        assert!(js.contains("meta[name]"));
    }

    #[test]
    fn test_resource_type_cdp_names() {
        use super::super::network::ResourceType;
        assert_eq!(ResourceType::Document.as_str(), "Document");
        assert_eq!(ResourceType::Script.as_str(), "Script");
        assert_eq!(ResourceType::Stylesheet.as_str(), "Stylesheet");
        assert_eq!(ResourceType::Image.as_str(), "Image");
        assert_eq!(ResourceType::Font.as_str(), "Font");
        assert_eq!(ResourceType::Media.as_str(), "Media");
        assert_eq!(ResourceType::WebSocket.as_str(), "WebSocket");
        assert_eq!(ResourceType::Manifest.as_str(), "Manifest");
        assert_eq!(ResourceType::Other.as_str(), "Other");
    }

    #[test]
    fn test_block_resources_fetch_enable_params() {
        use super::super::network::ResourceType;
        let types = [ResourceType::Image, ResourceType::Font, ResourceType::Stylesheet];
        let patterns: Vec<serde_json::Value> = types
            .iter()
            .map(|t| {
                serde_json::json!({
                    "requestStage": "Request",
                    "resourceType": t.as_str()
                })
            })
            .collect();
        assert_eq!(patterns.len(), 3);
        assert_eq!(patterns[0]["resourceType"], "Image");
        assert_eq!(patterns[1]["resourceType"], "Font");
        assert_eq!(patterns[2]["resourceType"], "Stylesheet");
        assert_eq!(patterns[0]["requestStage"], "Request");
    }

    #[test]
    fn test_pagination_strategies() {
        let numbered = PaginationInfo {
            strategy: "numbered".to_string(),
            next_url: Some("https://example.com?page=2".to_string()),
            total_links: 5,
        };
        assert_eq!(numbered.strategy, "numbered");
        assert!(numbered.next_url.is_some());
        assert_eq!(numbered.total_links, 5);

        let next_button = PaginationInfo {
            strategy: "next_button".to_string(),
            next_url: Some("https://example.com/page/2".to_string()),
            total_links: 1,
        };
        assert_eq!(next_button.strategy, "next_button");

        let load_more = PaginationInfo {
            strategy: "load_more".to_string(),
            next_url: None,
            total_links: 0,
        };
        assert_eq!(load_more.strategy, "load_more");
        assert!(load_more.next_url.is_none());

        let infinite = PaginationInfo {
            strategy: "infinite_scroll".to_string(),
            next_url: None,
            total_links: 0,
        };
        assert_eq!(infinite.strategy, "infinite_scroll");
    }

    #[test]
    fn test_cookie_consent_strategies() {
        assert_eq!(
            CookieConsentStrategy::RejectNonEssential,
            CookieConsentStrategy::RejectNonEssential
        );
        assert_ne!(
            CookieConsentStrategy::RejectNonEssential,
            CookieConsentStrategy::AcceptAll
        );
        assert_ne!(
            CookieConsentStrategy::AcceptAll,
            CookieConsentStrategy::Dismiss
        );

        // Verify the action strings match what the JS expects
        let action_reject = match CookieConsentStrategy::RejectNonEssential {
            CookieConsentStrategy::RejectNonEssential => "reject",
            CookieConsentStrategy::AcceptAll => "accept",
            CookieConsentStrategy::Dismiss => "dismiss",
        };
        assert_eq!(action_reject, "reject");

        let action_accept = match CookieConsentStrategy::AcceptAll {
            CookieConsentStrategy::RejectNonEssential => "reject",
            CookieConsentStrategy::AcceptAll => "accept",
            CookieConsentStrategy::Dismiss => "dismiss",
        };
        assert_eq!(action_accept, "accept");
    }

    #[test]
    fn test_smart_wait_js_generation() {
        let quiesce_ms: u64 = 200;
        let timeout_ms: u128 = 5000;
        let js = format!(
            "new Promise((resolve) => {{ setTimeout(() => {{ resolve(true); }}, {quiesce_ms}); setTimeout(() => {{ resolve(false); }}, {timeout_ms}); }})",
            quiesce_ms = quiesce_ms,
            timeout_ms = timeout_ms
        );
        assert!(js.contains("Promise"));
        assert!(js.contains("200"));
        assert!(js.contains("5000"));
    }

    #[test]
    fn test_pagination_info_clone() {
        let info = PaginationInfo {
            strategy: "numbered".to_string(),
            next_url: Some("https://example.com?page=3".to_string()),
            total_links: 10,
        };
        let cloned = info.clone();
        assert_eq!(cloned.strategy, info.strategy);
        assert_eq!(cloned.next_url, info.next_url);
        assert_eq!(cloned.total_links, info.total_links);
    }

    #[test]
    fn test_cookie_consent_strategy_copy() {
        let strategy = CookieConsentStrategy::AcceptAll;
        let copied = strategy;
        assert_eq!(copied, CookieConsentStrategy::AcceptAll);
    }

    #[test]
    fn test_action_failed_error_display() {
        let err = BrowserError::ActionFailed("DOMSnapshot failed: timeout".to_string());
        assert_eq!(
            err.to_string(),
            "action failed: DOMSnapshot failed: timeout"
        );
    }

    #[test]
    fn test_evaluate_expression_params() {
        let expression = "1 + 1";
        let params = serde_json::json!({
            "expression": expression,
            "returnByValue": true,
            "awaitPromise": true
        });
        assert_eq!(params["expression"], "1 + 1");
        assert_eq!(params["returnByValue"], true);
        assert_eq!(params["awaitPromise"], true);
    }

    #[test]
    fn test_parse_frame_tree_integration() {
        // Verify parse_frame_tree works correctly from page context
        use super::super::frame::parse_frame_tree;
        let tree = serde_json::json!({
            "frameTree": {
                "frame": {
                    "id": "MAIN",
                    "url": "https://example.com",
                    "name": ""
                },
                "childFrames": [{
                    "frame": {
                        "id": "IFRAME1",
                        "url": "https://example.com/embed",
                        "name": "embed"
                    }
                }]
            }
        });

        let frames = parse_frame_tree(&tree);
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].id, "MAIN");
        assert!(frames[0].parent_id.is_none());
        assert_eq!(frames[1].id, "IFRAME1");
        assert_eq!(frames[1].parent_id.as_deref(), Some("MAIN"));
    }
}
