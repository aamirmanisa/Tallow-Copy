//! Standard library: `tallow.browser` contract/facade metadata.
//!
//! This module is intentionally a **contract boundary** rather than a second
//! browser runtime. Live browser operations still route through the interpreter,
//! codegen FFI, and `src/browser/**`. The facade here gives operators and tests
//! a single, non-live place to ask what the accepted browser phases actually claim.

use super::StdlibResult;
use crate::interp::Value;

/// Machine-readable schema tag for the browser surface manifest.
pub const SURFACE_SCHEMA_VERSION: &str = "tallow.browser_surface_manifest.v1";
/// Machine-readable schema tag for the Phase 4 local fallback service status.
pub const FALLBACK_SERVICE_STATUS_SCHEMA_VERSION: &str =
    "tallow.browser_fallback_service_status.v1";

const COMPLETION_BOUNDARY: &str = "local_non_live_fallback_planner_and_fail_closed_boundaries_only";
const NON_CLAIM: &str = "Phase 4 does not claim live browser fallback execution, live scraping, screenshots/HAR/DOM capture, credentialed sessions, or production readiness";

/// Dispatch a `tallow.browser.*` contract/facade function call.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "surface_manifest" | "browser_surface_manifest" => Some(surface_manifest(args)),
        "pipe_transport_status" | "browser_pipe_transport_status" => {
            Some(pipe_transport_status(args))
        }
        "fallback_boundary" | "browser_fallback_boundary" => Some(fallback_boundary(args)),
        "fallback_service_status" | "browser_fallback_service_status" => {
            Some(fallback_service_status(args))
        }
        // Navigation entrypoints: fall through to the interpreter's REAL
        // builtins where they exist, so this facade never shadows live code:
        //   - "launch" / "new"  → interp.rs "Browser.launch" | "Browser.new"
        //     (real Chromium launch via src/browser/)
        //   - "goto" / "navigate" → interp.rs ("Page","goto") | ("Page","navigate")
        //     (real CDP navigation on a live Page object)
        //   - "new_page" → interp.rs ("Browser","new_page")
        // Only "new_context" has no real interpreter builtin, so it keeps the
        // contract-level stub below (returning None there would produce a
        // misleading "unknown function" error for a declared API).
        "new_context" => Some(browser_nav_stub(function, args)),
        // Legacy module-level form helpers — REAL page-driving code (label /
        // button / form locators via evaluate + Input dispatch) for the
        // `browser.select_option(page, ...)` module-call shape. ROADMAP #7:
        // Page-method spellings `page.fill/click/select(...)` are handled by
        // the interpreter's REAL ("Page","fill"/"click"/"select") CDP arms,
        // which this router never consults — the names below return None here
        // (=> `page.fill` always reaches the interp arm, never a facade stub).
        "select_option"
        | "fill_labeled"
        | "click_button"
        | "submit_form"
        | "fill_form" => Some(form_automation_dispatch(function, args)),
        // ROADMAP #9 — module-level Antibot.resolve route. REAL arm: runs the
        // orchestrator's detect → solve → retry loop on the given Page with
        // honest per-engine capability flags. The Page-method spelling
        // `page.resolve_antibot(url)` is handled by the interp.rs arm
        // (("Page","resolve_antibot")); this module arm exists for the
        // `browser.resolve_antibot(page, url)` call shape and NEVER shadows
        // the interp arms (method dispatch does not consult this router).
        "resolve_antibot" | "antibot_resolve" => Some(page_resolve_antibot(args)),
        _ => None,
    }
}

/// Dispatch a method/field read on browser contract structs.
pub fn dispatch_method(object: &Value, method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    let Value::Struct { name, fields } = object else {
        return None;
    };

    match name.as_str() {
        "BrowserSurfaceManifest"
        | "BrowserSurfaceEntry"
        | "BrowserPipeTransportStatus"
        | "BrowserFallbackBoundary"
        | "BrowserFallbackServiceStatus" => fields
            .iter()
            .find(|(field, _)| field == method)
            .map(|(_, value)| Ok(value.clone())),
        _ => None,
    }
}

fn surface_manifest(args: Vec<Value>) -> StdlibResult {
    ensure_no_args("browser.surface_manifest", &args)?;

    Ok(Value::Struct {
        name: "BrowserSurfaceManifest".to_string(),
        fields: vec![
            string_field("schema_version", SURFACE_SCHEMA_VERSION),
            string_field("phase", "phase4-browser-fallback-service"),
            string_field("completion_boundary", COMPLETION_BOUNDARY),
            bool_field("claims_live_browser_ready", false),
            bool_field("claims_production_fallback_ready", false),
            string_field("non_claim", NON_CLAIM),
            (
                "entries".to_string(),
                Value::Array(vec![
                    surface_entry(
                        "Browser.launch",
                        "runtime_entrypoint",
                        "implemented_non_live_contract_tested",
                        "cdp_websocket",
                        true,
                        true,
                        "tests/browser_codegen_integration.rs and non-live tests/browser_flow_runtime_integration.rs",
                    ),
                    surface_entry(
                        "Page.goto",
                        "runtime_entrypoint",
                        "implemented_mock_contract_tested",
                        "cdp_websocket",
                        true,
                        true,
                        "tests/browser_flow_runtime_integration.rs mock CDP navigation tests",
                    ),
                    surface_entry(
                        "cdp.pipe",
                        "transport",
                        "unsupported_fail_closed",
                        "cdp_pipe",
                        false,
                        true,
                        "src/browser/process.rs rejects use_pipe before launch; src/browser/cdp.rs connect_pipe returns an error",
                    ),
                    surface_entry(
                        "request_plan.browser_fallback",
                        "fallback_policy",
                        "local_planner_available_live_execution_fail_closed",
                        "request_plan_runner",
                        false,
                        true,
                        "Phase 4 adds a local/non-live planner; live request-plan execution still fails closed before network I/O",
                    ),
                    surface_entry(
                        "browser_fallback.local_planner",
                        "fallback_service",
                        "implemented_local_non_live_planner_tested",
                        "planner_only_no_cdp",
                        false,
                        true,
                        "src/browser/fallback.rs and tests/browser_fallback_service.rs prove reason codes, budgets, artifact hooks, and no live I/O",
                    ),
                    surface_entry(
                        "stdlib.browser_facade",
                        "contract_facade",
                        "implemented_contract_metadata_only",
                        "non_live_stdlib_dispatch",
                        false,
                        false,
                        "src/stdlib/browser.rs routes manifest, pipe status, and fallback boundary metadata",
                    ),
                    surface_entry(
                        "BrowserPool.create (egress map)",
                        "egress_control",
                        "implemented_interp_routed",
                        "browser_pool_resolve_proxy",
                        false,
                        true,
                        "interp.rs BrowserPool.create accepts an OPTIONAL trailing map {proxy, tor, stealth, tier}; map wins over TALLOW_PROXY/TALLOW_TOR (env stays the fallback), tier:\"direct\" is an explicit direct choice (no env inheritance, no leak warning), stealth rides BrowserConfig.stealth; pool.rs resolve_proxy routes the URL into per-instance BrowserConfig.proxy -> Chrome --proxy-server (instance_launch_config). Non-live tested (browser::pool + interp egress tests).",
                    ),
                    surface_entry(
                        "Page.goto_antibot (egress map)",
                        "egress_control",
                        "implemented_interp_routed",
                        "antibot_relaunch_proxy",
                        false,
                        true,
                        "interp.rs Page.goto_antibot accepts an OPTIONAL second map {proxy, tor, stealth, tier}; explicit proxy joins the orchestrator pool and wins in the relaunch BrowserConfig.proxy (--proxy-server), stealth toggles the relaunch config, tor:true enables Tor fallback + per-domain isolation, tier:\"direct\" disables Tor fallback. Absent map = historical behavior. Live relaunch remains human-gated.",
                    ),
                ]),
            ),
        ],
    })
}

fn pipe_transport_status(args: Vec<Value>) -> StdlibResult {
    ensure_no_args("browser.pipe_transport_status", &args)?;

    Ok(Value::Struct {
        name: "BrowserPipeTransportStatus".to_string(),
        fields: vec![
            string_field("transport", "cdp_pipe"),
            string_field("status", "unsupported_fail_closed"),
            bool_field("rejects_before_launch", true),
            bool_field("opens_debug_port", false),
            bool_field("launches_browser", false),
            bool_field("claims_lower_latency", false),
            string_field(
                "operator_action",
                "leave browser.use_pipe=false; use WebSocket CDP transport",
            ),
            string_field(
                "evidence",
                "BrowserProcess::launch rejects use_pipe=true before spawning Chrome; CdpClient::connect_pipe returns a not-implemented error",
            ),
        ],
    })
}

fn fallback_boundary(args: Vec<Value>) -> StdlibResult {
    ensure_no_args("browser.fallback_boundary", &args)?;

    Ok(Value::Struct {
        name: "BrowserFallbackBoundary".to_string(),
        fields: vec![
            string_field("status", "unsupported_fail_closed_for_live_execution"),
            bool_field("mock_cdp_navigation_event_fallback_tested", true),
            bool_field("http_to_live_browser_fallback_ready", false),
            bool_field("claims_production_fallback_ready", false),
            string_field(
                "allowed_phase3_proof",
                "non-live/mock CDP tests, zero-I/O fail-closed probes, and Phase 4 local planner decisions",
            ),
            string_field(
                "human_gate",
                "live browser launch or live external scraping requires explicit approval",
            ),
        ],
    })
}

fn fallback_service_status(args: Vec<Value>) -> StdlibResult {
    ensure_no_args("browser.fallback_service_status", &args)?;

    Ok(Value::Struct {
        name: "BrowserFallbackServiceStatus".to_string(),
        fields: vec![
            string_field("schema_version", FALLBACK_SERVICE_STATUS_SCHEMA_VERSION),
            string_field("phase", "phase4-browser-fallback-service"),
            string_field("status", "implemented_local_non_live_planner_tested"),
            bool_field("reason_codes_supported", true),
            bool_field("budgets_supported", true),
            bool_field("artifact_policy_hooks_supported", true),
            bool_field("launches_browser", false),
            bool_field("performs_network_io", false),
            bool_field("captures_screenshots_har_dom", false),
            bool_field("uses_credentials_or_sessions", false),
            string_field("pipe_status", "unsupported_fail_closed"),
            string_field(
                "artifact_manifest",
                "artifacts/phase4/browser-fallback-service-local/artifact_manifest.json",
            ),
            string_field(
                "non_claim",
                "local planner/service boundary only; live/production fallback remains human-gated",
            ),
        ],
    })
}

fn ensure_no_args(function: &str, args: &[Value]) -> Result<(), String> {
    if args.is_empty() {
        Ok(())
    } else {
        Err(format!("{function}: expected no arguments"))
    }
}

/// Browser navigation stub — provides a contract-level dispatch so the
/// typechecker accepts browser navigation calls (goto, navigate, launch,
/// new_page, new_context). Live execution routes through the interpreter and
/// `src/browser/` CDP runtime, not through this stdlib facade.
fn browser_nav_stub(function: &str, args: Vec<Value>) -> StdlibResult {
    if args.is_empty() {
        Err(format!(
            "browser.{function}: requires a URL argument; live execution \
             routes through the interpreter and CDP runtime (src/browser/)"
        ))
    } else {
        Ok(Value::String(format!(
            "browser.{function} — contract-level dispatch; live execution hard-gated \
             (TALLOW_RUN_BROWSER_LIVE_TESTS=1, requires Chrome)",
        )))
    }
}

// ── Form Automation API ─────────────────────────────────────────────
//
// Real CDP-based form automation. Each function extracts a Page handle
// from the first argument and performs live DOM interactions via CDP.
// Async CDP calls are bridged through the global tokio runtime.

/// Extract a `Page` handle from a Value argument.
fn extract_page(args: &[Value], idx: usize) -> Result<&crate::browser::Page, String> {
    match args.get(idx) {
        Some(Value::BrowserObject(bh)) if bh.kind == "Page" => bh
            .handle
            .downcast_ref::<crate::browser::Page>()
            .ok_or_else(|| "browser handle is not a Page".to_string()),
        Some(v) => Err(format!(
            "argument {}: expected Page, got {}",
            idx + 1,
            crate::interp::type_name(v)
        )),
        None => Err(format!("missing argument {} (Page)", idx + 1)),
    }
}

/// Extract a String from a Value argument.
fn extract_string(args: &[Value], idx: usize, name: &str) -> Result<String, String> {
    match args.get(idx) {
        Some(v) => {
            let s = v.as_string();
            if s.is_empty() && !matches!(v, Value::String(_)) {
                Err(format!("{name}: expected a string"))
            } else {
                Ok(s)
            }
        }
        None => Err(format!("missing argument {} ({name})", idx + 1)),
    }
}

/// Extract an optional i64 from a Value argument.
fn extract_optional_bool(args: &[Value], idx: usize) -> Result<bool, String> {
    match args.get(idx) {
        Some(Value::Bool(b)) => Ok(*b),
        None => Ok(false), // default
        Some(v) => Err(format!(
            "argument {}: expected bool, got {}",
            idx + 1,
            crate::interp::type_name(v)
        )),
    }
}

/// Extract a fields map from a Value argument.
fn extract_fields_map(args: &[Value], idx: usize) -> Result<Vec<(String, String)>, String> {
    match args.get(idx) {
        Some(Value::Map(entries)) => {
            let mut out = Vec::new();
            for (k, v) in entries {
                out.push((k.as_string(), v.as_string()));
            }
            Ok(out)
        }
        None => Err(format!("missing argument {} (fields map)", idx + 1)),
        Some(v) => Err(format!(
            "argument {}: expected map, got {}",
            idx + 1,
            crate::interp::type_name(v)
        )),
    }
}

/// `browser.select_option(page, dropdown_selector, option_text)` — CDP approach:
///  1. Query the <select> element by CSS selector
///  2. Use element.select_option(SelectBy::Label) to pick the matching <option>
fn page_select_option(args: Vec<Value>) -> StdlibResult {
    let page = extract_page(&args, 0)?;
    let dropdown_selector = extract_string(&args, 1, "dropdown_selector")?;
    let option_text = extract_string(&args, 2, "option_text")?;

    let rt = crate::runtime::get_runtime();
    rt.block_on(async {
        let select_el = page
            .query_selector(&dropdown_selector)
            .await
            .map_err(|e| format!("failed to find <select> '{}': {e}", dropdown_selector))?
            .ok_or_else(|| {
                format!("no element matching '{}' found", dropdown_selector)
            })?;

        select_el
            .select_option(crate::browser::interaction::SelectBy::Label(option_text))
            .await
            .map_err(|e| format!("failed to select option: {e}"))?;

        Ok::<_, String>(Value::Ok(Box::new(Value::Nil)))
    })
}

/// `browser.fill_labeled(page, label_text, value)` —
///  1. Runtime.evaluate to find <label> with matching textContent
///  2. If label has `for` attribute, find the input by id
///  3. Otherwise traverse to the next input/select/textarea sibling
///  4. Use ElementHandle::type_text() to fill
fn page_fill_labeled(args: Vec<Value>) -> StdlibResult {
    let page = extract_page(&args, 0)?;
    let label_text = extract_string(&args, 1, "label_text")?;
    let value = extract_string(&args, 2, "value")?;

    let rt = crate::runtime::get_runtime();
    rt.block_on(async {
        // Build JS to find the input associated with a label
        let escaped_label = crate::browser::page::escape_js_string(&label_text);
        let js = format!(
            r#"(function() {{
    var labels = Array.from(document.querySelectorAll('label'));
    var found = labels.find(function(l) {{
        return l.textContent.trim() === '{escaped_label}';
    }});
    if (!found) return null;
    // If label has 'for' attribute, find the input by id
    var forAttr = found.getAttribute('for');
    if (forAttr) {{
        var el = document.getElementById(forAttr);
        if (el) return el;
    }}
    // Otherwise, look for input/select/textarea inside the label or as next sibling
    var input = found.querySelector('input, select, textarea');
    if (input) return input;
    // Check next sibling
    var sibling = found.nextElementSibling;
    while (sibling) {{
        if (['INPUT', 'SELECT', 'TEXTAREA'].includes(sibling.tagName)) return sibling;
        var nested = sibling.querySelector('input, select, textarea');
        if (nested) return nested;
        sibling = sibling.nextElementSibling;
    }}
    return null;
}})()"#
        );

        let result = page
            .evaluate_raw(&js)
            .await
            .map_err(|e| format!("failed to find labeled input: {e}"))?;

        // Check if we got a remote object (element found) or null
        if result.get("result").and_then(|r| r.get("subtype")) == Some(&serde_json::Value::String("null".to_string()))
            || result.get("result").and_then(|r| r.get("type")) == Some(&serde_json::Value::String("undefined".to_string()))
        {
            return Err(format!(
                "no input element found for label '{}'",
                label_text
            ));
        }

        // If we got an object, extract its objectId and create an ElementHandle
        if let Some(object_id) = result
            .get("result")
            .and_then(|r| r.get("objectId"))
            .and_then(|v| v.as_str())
        {
            let el = crate::browser::element::ElementHandle {
                client: page.client.clone(),
                session_id: page.session_id.clone(),
                remote_object_id: object_id.to_string(),
            };
            el.type_text(&value, Some(20))
                .await
                .map_err(|e| format!("failed to type text: {e}"))?;
            return Ok(Value::Ok(Box::new(Value::Nil)));
        }

        // If we got a value directly (not an object), also try the fallback approach
        Err(format!(
            "could not create element handle for label '{}'",
            label_text
        ))
    })
}

/// `browser.click_button(page, button_text)` —
///  1. Runtime.evaluate to find button/input[type="submit"]/a.btn with matching text
///  2. Click the element via CDP
fn page_click_button(args: Vec<Value>) -> StdlibResult {
    let page = extract_page(&args, 0)?;
    let button_text = extract_string(&args, 1, "button_text")?;

    let rt = crate::runtime::get_runtime();
    rt.block_on(async {
        let escaped_text = crate::browser::page::escape_js_string(&button_text);
        let js = format!(
            r#"(function() {{
    var buttons = Array.from(document.querySelectorAll('button, input[type="submit"], a.btn, [role="button"]'));
    var found = buttons.find(function(el) {{
        return (el.textContent || el.value || '').trim().includes('{escaped_text}');
    }});
    return found || null;
}})()"#
        );

        let result = page
            .evaluate_raw(&js)
            .await
            .map_err(|e| format!("failed to find button: {e}"))?;

        if let Some(object_id) = result
            .get("result")
            .and_then(|r| r.get("objectId"))
            .and_then(|v| v.as_str())
        {
            let el = crate::browser::element::ElementHandle {
                client: page.client.clone(),
                session_id: page.session_id.clone(),
                remote_object_id: object_id.to_string(),
            };
            el.click(crate::browser::interaction::ClickOptions::default())
                .await
                .map_err(|e| format!("failed to click button: {e}"))?;
            return Ok(Value::Ok(Box::new(Value::Nil)));
        }

        // Fallback: try query_selector for button-like elements containing the text
        let selectors = [
            format!("button:has-text('{escaped_text}')"),
            format!("input[type='submit'][value*='{escaped_text}']"),
        ];
        for sel in &selectors {
            if let Ok(Some(el)) = page.query_selector(sel).await {
                el.click(crate::browser::interaction::ClickOptions::default())
                    .await
                    .map_err(|e| format!("failed to click button: {e}"))?;
                return Ok(Value::Ok(Box::new(Value::Nil)));
            }
        }

        Err(format!("no button found matching '{}'", button_text))
    })
}

/// `browser.submit_form(page, form_selector)` —
///  1. Runtime.evaluate: document.querySelector(form_selector).submit()
fn page_submit_form(args: Vec<Value>) -> StdlibResult {
    let page = extract_page(&args, 0)?;
    let form_selector = extract_string(&args, 1, "form_selector")?;

    let rt = crate::runtime::get_runtime();
    rt.block_on(async {
        let escaped = crate::browser::page::escape_js_string(&form_selector);
        let js = format!(
            "var f = document.querySelector('{escaped}'); if (f) {{ f.submit(); 'submitted' }} else {{ 'not_found' }}"
        );

        let result = page
            .evaluate_raw(&js)
            .await
            .map_err(|e| format!("failed to submit form: {e}"))?;

        let value = result
            .get("result")
            .and_then(|r| r.get("value"))
            .and_then(|v| v.as_str())
            .unwrap_or("");

        if value == "not_found" {
            Err(format!("form not found: '{}'", form_selector))
        } else {
            Ok(Value::Ok(Box::new(Value::Nil)))
        }
    })
}

/// `browser.fill_form(page, fields, submit)` —
///  1. For each (label_name, value) in the fields map:
///     a. Find label matching the key → get associated input
///     b. Fill the input with the value
///  2. If submit=true, find and click a submit button
fn page_fill_form(args: Vec<Value>) -> StdlibResult {
    let page = extract_page(&args, 0)?;
    let fields = extract_fields_map(&args, 1)?;
    let submit = extract_optional_bool(&args, 2)?;

    if fields.is_empty() {
        return Err("fill_form: fields map must not be empty".to_string());
    }

    let rt = crate::runtime::get_runtime();
    rt.block_on(async {
        // Build combined JS to find all inputs at once
        let mut js_parts: Vec<String> = Vec::new();
        for (i, (label_text, _value)) in fields.iter().enumerate() {
            let escaped_label = crate::browser::page::escape_js_string(label_text);
            js_parts.push(format!(
                r#"labels[{i}] = Array.from(document.querySelectorAll('label')).find(function(l) {{ return l.textContent.trim() === '{escaped_label}'; }});"#
            ));
            js_parts.push(format!(
                r#"if (labels[{i}]) {{
    var forAttr = labels[{i}].getAttribute('for');
    if (forAttr) {{
        inputs[{i}] = document.getElementById(forAttr);
    }} else {{
        inputs[{i}] = labels[{i}].querySelector('input, select, textarea');
        if (!inputs[{i}]) {{
            var sib = labels[{i}].nextElementSibling;
            while (sib) {{
                if (['INPUT', 'SELECT', 'TEXTAREA'].includes(sib.tagName)) {{ inputs[{i}] = sib; break; }}
                var nested = sib.querySelector('input, select, textarea');
                if (nested) {{ inputs[{i}] = nested; break; }}
                sib = sib.nextElementSibling;
            }}
        }}
    }}
}}"#
            ));
        }

        let n = fields.len();
        let combined_js = format!(
            r#"(function() {{
    var labels = new Array({n});
    var inputs = new Array({n});
    {}
    return inputs.map(function(el, idx) {{
        if (!el) return null;
        // Return objectId-compatible info
        return {{ tagName: el.tagName, type: el.type || '', id: el.id || '', name: el.name || '', idx: idx }};
    }});
}})()"#,
            js_parts.join("\n")
        );

        let result = page
            .evaluate_raw(&combined_js)
            .await
            .map_err(|e| format!("failed to find form fields: {e}"))?;

        // For each field, fill via fill_labeled (simpler and handles edge cases)
        let mut errors: Vec<String> = Vec::new();
        for (label_text, value) in &fields {
            let escaped_label = crate::browser::page::escape_js_string(label_text);
            let fill_js = format!(
                r#"(function() {{
    var labels = Array.from(document.querySelectorAll('label'));
    var found = labels.find(function(l) {{ return l.textContent.trim() === '{escaped_label}'; }});
    if (!found) return null;
    var forAttr = found.getAttribute('for');
    var el = null;
    if (forAttr) {{
        el = document.getElementById(forAttr);
    }} else {{
        el = found.querySelector('input, select, textarea');
        if (!el) {{
            var sib = found.nextElementSibling;
            while (sib) {{
                if (['INPUT', 'SELECT', 'TEXTAREA'].includes(sib.tagName)) {{ el = sib; break; }}
                var nested = sib.querySelector('input, select, textarea');
                if (nested) {{ el = nested; break; }}
                sib = sib.nextElementSibling;
            }}
        }}
    }}
    return el || null;
}})()"#
            );

            let fill_result = page.evaluate_raw(&fill_js).await.map_err(|e| e.to_string())?;

            if let Some(object_id) = fill_result
                .get("result")
                .and_then(|r| r.get("objectId"))
                .and_then(|v| v.as_str())
            {
                let el = crate::browser::element::ElementHandle {
                    client: page.client.clone(),
                    session_id: page.session_id.clone(),
                    remote_object_id: object_id.to_string(),
                };
                if let Err(e) = el.type_text(value, Some(15)).await {
                    errors.push(format!("field '{}': {}", label_text, e));
                }
            } else {
                errors.push(format!("field '{}': input element not found", label_text));
            }
        }

        if !errors.is_empty() {
            return Err(format!("fill_form errors: {}", errors.join("; ")));
        }

        // Submit if requested
        if submit {
            let submit_js = r#"(function() {
    var btn = document.querySelector('button[type="submit"], input[type="submit"]');
    if (btn) return btn;
    // Try to find first form and submit it
    var form = document.querySelector('form');
    if (form) { form.submit(); return 'submitted'; }
    return null;
})()"#;

            let sub_result = page
                .evaluate_raw(submit_js)
                .await
                .map_err(|e| format!("submit failed: {e}"))?;

            if let Some(object_id) = sub_result
                .get("result")
                .and_then(|r| r.get("objectId"))
                .and_then(|v| v.as_str())
            {
                let btn = crate::browser::element::ElementHandle {
                    client: page.client.clone(),
                    session_id: page.session_id.clone(),
                    remote_object_id: object_id.to_string(),
                };
                btn.click(crate::browser::interaction::ClickOptions::default())
                    .await
                    .map_err(|e| format!("submit click failed: {e}"))?;
            }
            // If 'submitted' string was returned, already done via JS
        }

        Ok(Value::Ok(Box::new(Value::Nil)))
    })
}

/// Convert an orchestrator `ResolveReport` into the .tl-facing struct shape
/// shared by the module-level `browser.resolve_antibot` arm and (via
/// `page_resolve_antibot`) callers.
fn resolve_report_to_value(report: &crate::browser::antibot::ResolveReport) -> Value {
    let steps: Vec<Value> = report
        .steps
        .iter()
        .map(|s| Value::Struct {
            name: "AntibotResolveStep".to_string(),
            fields: vec![
                ("engine".to_string(), Value::String(s.engine.clone())),
                ("available".to_string(), Value::Bool(s.available)),
                ("ran".to_string(), Value::Bool(s.ran)),
                ("note".to_string(), Value::String(s.note.clone())),
            ],
        })
        .collect();
    Value::Struct {
        name: "AntibotResolveReport".to_string(),
        fields: vec![
            ("url".to_string(), Value::String(report.url.clone())),
            ("resolved".to_string(), Value::Bool(report.resolved)),
            ("final_status".to_string(), Value::Int(report.final_status as i128)),
            ("attempts".to_string(), Value::Int(report.attempts as i128)),
            ("body_hint".to_string(), Value::String(report.body_hint.clone())),
            ("steps".to_string(), Value::Array(steps)),
        ],
    }
}

/// `browser.resolve_antibot(page, url [, opts])` — ROADMAP #9 module-level
/// route for the real orchestrator resolve loop (detect → solve → retry over
/// the page's CURRENT egress). `opts` may carry `solver_key` /
/// `solver_service` to arm the external CAPTCHA solver leg. Returns an
/// `AntibotResolveReport` struct with honest per-engine capability flags, or
/// an Err when even the first navigation fails or egress is dishonest.
fn page_resolve_antibot(args: Vec<Value>) -> StdlibResult {
    let page = extract_page(&args, 0)?;
    let url = extract_string(&args, 1, "url")?;

    // Optional third map arg {solver_key, solver_service}.
    let solver = match args.get(2) {
        Some(Value::Map(entries)) => {
            let key = entries.iter().find(|(k, _)| {
                matches!(k, Value::String(s) if s == "solver_key")
            });
            match key {
                Some((_, Value::String(k))) if !k.is_empty() => {
                    let service: String = entries
                        .iter()
                        .find(|(k, _)| matches!(k, Value::String(s) if s == "solver_service"))
                        .map(|(_, v)| v.as_string())
                        .unwrap_or_default();
                    let service = if service.is_empty() {
                        "https://api.2captcha.com".to_string()
                    } else {
                        service
                    };
                    Some(crate::browser::captcha::CaptchaSolverConfig::new(k, &service))
                }
                _ => None,
            }
        }
        _ => None,
    };

    let settings = crate::browser::AntiBotSettings {
        warmup_enabled: false,
        cookie_farm_enabled: false,
        // resolve keeps the page's CURRENT egress — the pool check must not
        // fail a legitimately direct page; direct is the explicit consent here.
        allow_direct_egress: true,
        captcha_solver: solver,
        ..Default::default()
    };
    let mut orchestrator = crate::browser::AntiBotOrchestrator::with_settings(settings);

    let rt = crate::runtime::get_runtime();
    rt.block_on(async move {
        match orchestrator.resolve(page, &url).await {
            Ok(report) => Ok(Value::Ok(Box::new(resolve_report_to_value(&report)))),
            Err(e) => Ok(Value::Err(Box::new(Value::String(e.to_string())))),
        }
    })
}

fn form_automation_dispatch(function: &str, args: Vec<Value>) -> StdlibResult {
    match function {
        "select_option" => page_select_option(args),
        "fill_labeled" => page_fill_labeled(args),
        "click_button" => page_click_button(args),
        "submit_form" => page_submit_form(args),
        "fill_form" => page_fill_form(args),
        _ => Ok(Value::String(format!(
            "browser.{function} — unknown form automation function"
        ))),
    }
}

fn surface_entry(
    name: &str,
    category: &str,
    status: &str,
    transport: &str,
    requires_live_gate: bool,
    fail_closed: bool,
    evidence: &str,
) -> Value {
    Value::Struct {
        name: "BrowserSurfaceEntry".to_string(),
        fields: vec![
            string_field("name", name),
            string_field("category", category),
            string_field("status", status),
            string_field("transport", transport),
            bool_field("requires_live_gate", requires_live_gate),
            bool_field("fail_closed", fail_closed),
            string_field("evidence", evidence),
        ],
    }
}

fn string_field(name: &str, value: &str) -> (String, Value) {
    (name.to_string(), Value::String(value.to_string()))
}

fn bool_field(name: &str, value: bool) -> (String, Value) {
    (name.to_string(), Value::Bool(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field<'a>(fields: &'a [(String, Value)], name: &str) -> &'a Value {
        fields
            .iter()
            .find(|(field_name, _)| field_name == name)
            .map(|(_, value)| value)
            .unwrap_or_else(|| panic!("missing field {name}"))
    }

    fn bool_field_value(fields: &[(String, Value)], name: &str) -> bool {
        match field(fields, name) {
            Value::Bool(value) => *value,
            other => panic!("expected bool field {name}, got {other:?}"),
        }
    }

    #[test]
    fn surface_manifest_is_non_live_boundary() {
        let Value::Struct { name, fields } = surface_manifest(vec![]).unwrap() else {
            panic!("expected surface manifest struct");
        };
        assert_eq!(name, "BrowserSurfaceManifest");
        assert_eq!(
            field(&fields, "schema_version").as_string(),
            SURFACE_SCHEMA_VERSION
        );
        assert!(!bool_field_value(&fields, "claims_live_browser_ready"));
        assert!(!bool_field_value(
            &fields,
            "claims_production_fallback_ready"
        ));
    }

    #[test]
    fn pipe_status_is_fail_closed() {
        let Value::Struct { fields, .. } = pipe_transport_status(vec![]).unwrap() else {
            panic!("expected pipe status struct");
        };
        assert_eq!(
            field(&fields, "status").as_string(),
            "unsupported_fail_closed"
        );
        assert!(bool_field_value(&fields, "rejects_before_launch"));
        assert!(!bool_field_value(&fields, "launches_browser"));
    }

    #[test]
    fn page_method_names_never_shadow_real_interp_arms() {
        // ROADMAP #7 guard: the REAL ("Page","fill")/("Page","click")/
        // ("Page","select") arms live in interp.rs method dispatch. This
        // stdlib facade must return None for those names so method calls
        // always reach the interpreter arms — never a facade stub.
        for method in ["fill", "fill_field", "fill_input", "click", "click_selector", "select"] {
            assert!(
                dispatch(method, vec![]).is_none(),
                "facade must not shadow the interp Page.{method} arm"
            );
        }
        // The legacy module-level form functions keep their real route.
        assert!(
            dispatch("select_option", vec![]).is_some(),
            "legacy select_option module fn still routed"
        );
        assert!(
            dispatch("fill_labeled", vec![]).is_some(),
            "legacy fill_labeled module fn still routed"
        );
    }

    #[test]
    fn resolve_antibot_requires_page_and_url() {
        // ROADMAP #9 module-level route: honest argument validation before any
        // engine runs (no page = no live browser touch).
        let err = dispatch("resolve_antibot", vec![])
            .expect("resolve_antibot is a routed module fn")
            .expect_err("no args must fail honestly");
        assert!(err.contains("missing argument 1"), "got: {err}");

        let err = dispatch(
            "antibot_resolve",
            vec![Value::Int(7)],
        )
        .expect("antibot_resolve alias routed")
        .expect_err("non-Page first arg must fail honestly");
        assert!(err.contains("expected Page"), "got: {err}");
    }

    #[test]
    fn resolve_report_value_shape_carries_steps() {
        // The .tl-facing report shape: resolved flag + status + steps array of
        // {engine, available, ran, note} capability tuples.
        let mut report = crate::browser::antibot::ResolveReport::new("https://example.test");
        report.resolved = false;
        report.final_status = 403;
        report.attempts = 1;
        report.body_hint = "verify you are a human".into();
        report.steps.push(crate::browser::antibot::ResolveStep {
            engine: "captcha.solve".into(),
            available: false,
            ran: false,
            note: "no solver configured".into(),
        });
        let Value::Struct { name, fields } = resolve_report_to_value(&report) else {
            panic!("expected struct");
        };
        assert_eq!(name, "AntibotResolveReport");
        assert!(!bool_field_value(&fields, "resolved"));
        assert_eq!(field(&fields, "final_status").as_string(), "403");
        let Value::Array(steps) = field(&fields, "steps") else {
            panic!("expected steps array");
        };
        assert_eq!(steps.len(), 1);
        let Value::Struct { name: sname, fields: sfields } = &steps[0] else {
            panic!("expected step struct");
        };
        assert_eq!(sname, "AntibotResolveStep");
        assert!(!bool_field_value(sfields, "available"));
        assert!(!bool_field_value(sfields, "ran"));
        assert_eq!(field(sfields, "engine").as_string(), "captcha.solve");
    }
}
