//! Standard library: `tallow.http` -- HTTP client/server.

use super::StdlibResult;
use crate::interp::Value;

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read as IoRead, Write as IoWrite};
use std::net::TcpListener;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

/// Global storage for active TcpListeners keyed by port.
static HTTP_LISTENERS: LazyLock<Mutex<HashMap<u16, TcpListener>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Global storage for active TcpStreams keyed by stream_id.
static HTTP_STREAMS: LazyLock<Mutex<HashMap<u64, std::net::TcpStream>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Counter for stream IDs.
static STREAM_ID_COUNTER: LazyLock<Mutex<u64>> = LazyLock::new(|| Mutex::new(0));

/// Dispatch a `tallow.http.*` function call.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "get" => Some(http_get(args)),
        "post" => Some(http_post(args)),
        "put" => Some(http_request("PUT", args)),
        "delete" => Some(http_request("DELETE", args)),
        "listen" => Some(http_listen(args)),
        // Client/Server constructors still fall through to interp.rs inline
        "Client" | "Server" => None,
        "server" => Some(http_listen(args)),
        _ => None,
    }
}

/// Dispatch a method call on an HTTP object.
pub fn dispatch_method(object: &Value, method: &str, args: Vec<Value>) -> Option<StdlibResult> {
    if let Value::Struct { name, .. } = object {
        match name.as_str() {
            "HttpListener" => Some(listener_method(object, method, args)),
            "Response" => Some(response_method(object, method, args)),
            _ => None,
        }
    } else {
        None
    }
}

// â”€â”€ HTTP Client â”€â”€

/// Detect proxy from TALLOW_PROXY or TALLOW_TOR env vars.
fn detect_proxy() -> Option<ureq::Proxy> {
    // Explicit proxy URL: TALLOW_PROXY=socks5://127.0.0.1:9050
    if let Ok(proxy_url) = std::env::var("TALLOW_PROXY") {
        if !proxy_url.is_empty() {
            return ureq::Proxy::new(&proxy_url).ok();
        }
    }
    // Tor shorthand: TALLOW_TOR=1 â†’ socks5://127.0.0.1:9050
    if std::env::var("TALLOW_TOR")
        .map(|v| v == "1")
        .unwrap_or(false)
    {
        return ureq::Proxy::new("socks5://127.0.0.1:9050").ok();
    }
    None
}

/// Build an agent with standard per-phase timeouts and optional proxy.
fn build_agent(timeout: Option<Duration>) -> ureq::Agent {
    let t = timeout.unwrap_or(Duration::from_secs(30));
    let mut builder = ureq::Agent::config_builder()
        .timeout_global(None)
        .timeout_per_call(Some(t))
        .timeout_resolve(Some(Duration::from_secs(10)))
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_send_request(Some(Duration::from_secs(10)))
        .timeout_send_body(Some(t))
        .timeout_recv_response(Some(t))
        .timeout_recv_body(Some(t))
        .https_only(false);

    if let Some(proxy) = detect_proxy() {
        builder = builder.proxy(Some(proxy));
    }
    builder.build().new_agent()
}

/// Shared agent for connection pooling and TLS session reuse.
static SHARED_AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| build_agent(None));

fn extract_headers(args: &[Value]) -> HashMap<String, String> {
    let mut headers = HashMap::new();
    for arg in args {
        if let Value::Map(entries) = arg {
            for (k, v) in entries {
                headers.insert(k.as_string(), v.as_string());
            }
        }
    }
    headers
}

fn extract_timeout(args: &[Value]) -> Option<Duration> {
    for arg in args {
        if let Value::Int(ms) = arg {
            if *ms > 0 {
                return Some(Duration::from_millis(*ms as u64));
            }
        }
    }
    None
}

/// Build an agent with per-call timeout, reusing the shared agent when
/// no custom timeout is specified.
fn get_agent(timeout: Option<Duration>) -> ureq::Agent {
    match timeout {
        Some(t) => build_agent(Some(t)),
        None => SHARED_AGENT.clone(),
    }
}

fn build_response_value(
    status: u16,
    body: Vec<u8>,
    url: &str,
    resp_headers: Vec<(String, String)>,
    time_ms: u64,
) -> Value {
    let header_map: Vec<(Value, Value)> = resp_headers
        .into_iter()
        .map(|(k, v)| (Value::String(k), Value::String(v)))
        .collect();
    Value::Struct {
        name: "Response".to_string(),
        fields: vec![
            ("status".to_string(), Value::Int(status as i128)),
            ("body".to_string(), Value::Bytes(body)),
            ("url".to_string(), Value::String(url.to_string())),
            ("time_ms".to_string(), Value::Int(time_ms as i128)),
            ("headers".to_string(), Value::Map(header_map)),
        ],
    }
}

fn response_body_bytes(object: &Value) -> Result<Vec<u8>, String> {
    if let Value::Struct { fields, .. } = object {
        let body = fields
            .iter()
            .find(|(name, _)| name == "body")
            .map(|(_, value)| value)
            .ok_or_else(|| "Response.text: missing body field".to_string())?;
        match body {
            Value::Bytes(bytes) => Ok(bytes.clone()),
            Value::String(text) => Ok(text.as_bytes().to_vec()),
            other => Err(format!("Response.body must be Bytes, got {other:?}")),
        }
    } else {
        Err("Response method called on non-struct".to_string())
    }
}

fn response_method(object: &Value, method: &str, _args: Vec<Value>) -> StdlibResult {
    match method {
        "text" => {
            let bytes = response_body_bytes(object)?;
            Ok(Value::String(String::from_utf8_lossy(&bytes).to_string()))
        }
        "json" => {
            let bytes = response_body_bytes(object)?;
            Ok(Value::Ok(Box::new(Value::String(
                String::from_utf8_lossy(&bytes).to_string(),
            ))))
        }
        _ => Err(format!("Response has no method '{method}'")),
    }
}

fn elapsed_ms_since(started: Instant) -> u64 {
    let elapsed_ms = started.elapsed().as_millis();
    elapsed_ms.min(u128::from(u64::MAX)) as u64
}

fn collect_response_headers(resp: &ureq::http::Response<ureq::Body>) -> Vec<(String, String)> {
    resp.headers()
        .iter()
        .map(|(name, value)| {
            (
                name.as_str().to_string(),
                value.to_str().unwrap_or("").to_string(),
            )
        })
        .collect()
}

fn http_get(args: Vec<Value>) -> StdlibResult {
    let url = args
        .first()
        .map(|v| v.as_string())
        .ok_or_else(|| "http.get requires a URL argument".to_string())?;

    let headers = extract_headers(&args[1..]);
    let timeout = extract_timeout(&args[1..]);
    let agent = get_agent(timeout);

    let mut req = agent.get(&url);
    for (k, v) in &headers {
        req = req.header(k.as_str(), v.as_str());
    }

    let started = Instant::now();
    match req.call() {
        Ok(resp) => {
            let status = resp.status().as_u16();
            let resp_headers = collect_response_headers(&resp);
            let body = resp.into_body().read_to_vec().unwrap_or_default();
            Ok(build_response_value(
                status,
                body,
                &url,
                resp_headers,
                elapsed_ms_since(started),
            ))
        }
        Err(e) => Ok(Value::Err(Box::new(Value::String(format!(
            "http.get: {e}"
        ))))),
    }
}

fn http_post(args: Vec<Value>) -> StdlibResult {
    let url = args
        .first()
        .map(|v| v.as_string())
        .ok_or_else(|| "http.post requires a URL argument".to_string())?;

    let body = args.get(1).map(|v| v.as_string()).unwrap_or_default();
    let headers = extract_headers(&args[2..]);
    let timeout = extract_timeout(&args[2..]);
    let agent = get_agent(timeout);

    let mut req = agent.post(&url);
    let mut has_ct = false;
    for (k, v) in &headers {
        req = req.header(k.as_str(), v.as_str());
        if k.eq_ignore_ascii_case("content-type") {
            has_ct = true;
        }
    }
    if !has_ct {
        req = req.header("Content-Type", "text/plain");
    }

    let started = Instant::now();
    match req.send(body.as_bytes()) {
        Ok(resp) => {
            let status = resp.status().as_u16();
            let resp_headers = collect_response_headers(&resp);
            let resp_body = resp.into_body().read_to_vec().unwrap_or_default();
            Ok(build_response_value(
                status,
                resp_body,
                &url,
                resp_headers,
                elapsed_ms_since(started),
            ))
        }
        Err(e) => Ok(Value::Err(Box::new(Value::String(format!(
            "http.post: {e}"
        ))))),
    }
}

fn http_request(method: &str, args: Vec<Value>) -> StdlibResult {
    let url = args
        .first()
        .map(|v| v.as_string())
        .ok_or_else(|| format!("http.{} requires a URL argument", method.to_lowercase()))?;

    let body = args.get(1).map(|v| v.as_string()).unwrap_or_default();
    let headers = extract_headers(&args[2..]);
    let timeout = extract_timeout(&args[2..]);
    let agent = get_agent(timeout);

    let method_lower = method.to_lowercase();
    let started = Instant::now();

    // ureq 3.x has typed builders: WithBody vs WithoutBody.
    // PUT has body, DELETE doesn't. Handle separately.
    let result: Result<ureq::http::Response<ureq::Body>, ureq::Error> = match method {
        "PUT" => {
            let mut req = agent.put(&url);
            for (k, v) in &headers {
                req = req.header(k.as_str(), v.as_str());
            }
            if body.is_empty() {
                req.send(&[] as &[u8])
            } else {
                req.send(body.as_bytes())
            }
        }
        _ => {
            // DELETE and others are WithoutBody
            let mut req = agent.delete(&url);
            for (k, v) in &headers {
                req = req.header(k.as_str(), v.as_str());
            }
            req.call()
        }
    };

    match result {
        Ok(resp) => {
            let status = resp.status().as_u16();
            let resp_headers = collect_response_headers(&resp);
            let resp_body = resp.into_body().read_to_vec().unwrap_or_default();
            Ok(build_response_value(
                status,
                resp_body,
                &url,
                resp_headers,
                elapsed_ms_since(started),
            ))
        }
        Err(e) => Ok(Value::Err(Box::new(Value::String(format!(
            "http.{method_lower}: {e}"
        ))))),
    }
}

// â”€â”€ HTTP Server â”€â”€

fn http_listen(args: Vec<Value>) -> StdlibResult {
    let port = args
        .first()
        .and_then(|v| match v {
            Value::Int(n) => Some(*n as u16),
            _ => None,
        })
        .unwrap_or(8080);

    let addr = format!("127.0.0.1:{port}");
    let listener = TcpListener::bind(&addr).map_err(|e| format!("http.listen: {e}"))?;

    let actual_port = listener.local_addr().map(|a| a.port()).unwrap_or(port);
    let actual_addr = format!("127.0.0.1:{actual_port}");

    let mut listeners = HTTP_LISTENERS.lock().unwrap();
    listeners.insert(actual_port, listener);

    Ok(Value::Struct {
        name: "HttpListener".to_string(),
        fields: vec![
            ("port".to_string(), Value::Int(actual_port as i128)),
            ("address".to_string(), Value::String(actual_addr)),
        ],
    })
}

fn listener_method(object: &Value, method: &str, args: Vec<Value>) -> StdlibResult {
    let port = if let Value::Struct { fields, .. } = object {
        fields
            .iter()
            .find(|(n, _)| n == "port")
            .and_then(|(_, v)| match v {
                Value::Int(n) => Some(*n as u16),
                _ => None,
            })
            .ok_or_else(|| "HttpListener: missing port field".to_string())?
    } else {
        return Err("HttpListener method called on non-struct".to_string());
    };

    match method {
        "accept" => listener_accept(port),
        "close" => listener_close(port),
        "respond" => {
            let request = args.first().ok_or("respond requires a request argument")?;
            let status = args
                .get(1)
                .and_then(|v| match v {
                    Value::Int(n) => Some(*n as u16),
                    _ => None,
                })
                .unwrap_or(200);
            let body = args.get(2).map(|v| v.as_string()).unwrap_or_default();

            let stream_id = if let Value::Struct { fields, .. } = request {
                fields
                    .iter()
                    .find(|(n, _)| n == "_stream_id")
                    .and_then(|(_, v)| match v {
                        Value::Int(n) => Some(*n as u64),
                        _ => None,
                    })
                    .ok_or_else(|| "respond: request missing _stream_id".to_string())?
            } else {
                return Err("respond: first argument must be an HttpRequest".to_string());
            };

            stream_respond(stream_id, status, &body)
        }
        _ => Err(format!("HttpListener has no method '{method}'")),
    }
}

fn listener_accept(port: u16) -> StdlibResult {
    let listeners = HTTP_LISTENERS.lock().unwrap();
    let listener = listeners
        .get(&port)
        .ok_or_else(|| format!("HttpListener on port {port} not found"))?;

    let (stream, _addr) = listener.accept().map_err(|e| format!("http accept: {e}"))?;

    // Clone stream for reading -- the original will be stored for responding
    let read_stream = stream
        .try_clone()
        .map_err(|e| format!("http stream clone: {e}"))?;

    let mut reader = BufReader::new(read_stream);
    let mut first_line = String::new();
    reader
        .read_line(&mut first_line)
        .map_err(|e| format!("http read: {e}"))?;

    let parts: Vec<&str> = first_line.trim().splitn(3, ' ').collect();
    let method = parts.first().unwrap_or(&"GET").to_string();
    let path = parts.get(1).unwrap_or(&"/").to_string();

    // Read headers
    let mut headers = Vec::new();
    let mut content_length: usize = 0;
    loop {
        let mut line = String::new();
        reader
            .read_line(&mut line)
            .map_err(|e| format!("http read headers: {e}"))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((key, value)) = trimmed.split_once(':') {
            let key = key.trim().to_string();
            let value = value.trim().to_string();
            if key.eq_ignore_ascii_case("content-length") {
                content_length = value.parse().unwrap_or(0);
            }
            headers.push((Value::String(key), Value::String(value)));
        }
    }

    // Read body if content-length > 0
    let body = if content_length > 0 {
        let mut body_buf = vec![0u8; content_length];
        reader
            .read_exact(&mut body_buf)
            .map_err(|e| format!("http read body: {e}"))?;
        String::from_utf8_lossy(&body_buf).to_string()
    } else {
        String::new()
    };

    // Store the stream for later respond()
    let stream_id = {
        let mut counter = STREAM_ID_COUNTER.lock().unwrap();
        *counter += 1;
        *counter
    };

    {
        let mut streams = HTTP_STREAMS.lock().unwrap();
        streams.insert(stream_id, stream);
    }

    Ok(Value::Struct {
        name: "HttpRequest".to_string(),
        fields: vec![
            ("method".to_string(), Value::String(method)),
            ("path".to_string(), Value::String(path)),
            ("headers".to_string(), Value::Map(headers)),
            ("body".to_string(), Value::String(body)),
            ("_stream_id".to_string(), Value::Int(stream_id as i128)),
        ],
    })
}

fn stream_respond(stream_id: u64, status: u16, body: &str) -> StdlibResult {
    let mut streams = HTTP_STREAMS.lock().unwrap();
    let stream = streams
        .remove(&stream_id)
        .ok_or_else(|| format!("respond: stream {stream_id} not found (already responded?)"))?;

    let status_text = match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        500 => "Internal Server Error",
        _ => "OK",
    };

    let response = format!(
        "HTTP/1.1 {status} {status_text}\r\nContent-Length: {}\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );

    let mut writer = stream;
    writer
        .write_all(response.as_bytes())
        .map_err(|e| format!("respond write: {e}"))?;
    writer.flush().map_err(|e| format!("respond flush: {e}"))?;

    Ok(Value::Nil)
}

fn listener_close(port: u16) -> StdlibResult {
    let mut listeners = HTTP_LISTENERS.lock().unwrap();
    listeners.remove(&port);
    Ok(Value::Nil)
}

/// POST a JSON body to `url` and return the response body, or an error string.
///
/// Used by `OtelExporter.export()` (OTLP format) to send spans/metrics to a
/// configured collector endpoint.  Deliberately separate from the interpreter's
/// main fetch path so it can be called from `call_otel_sentinel` without
/// needing access to the `Interpreter` instance.
pub fn post_json_blocking(url: &str, body: &str) -> Result<String, String> {
    let agent = SHARED_AGENT.clone();
    match agent
        .post(url)
        .header("Content-Type", "application/json")
        .send(body.as_bytes())
    {
        Ok(resp) => {
            let status = resp.status().as_u16();
            let text = resp.into_body().read_to_string().unwrap_or_default();
            if (200..300).contains(&status) {
                Ok(text)
            } else {
                Err(format!("HTTP {}: {}", status, text))
            }
        }
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn response_value_includes_declared_time_ms_field() {
        let response = build_response_value(
            200,
            b"ok".to_vec(),
            "https://example.test",
            vec![("content-type".to_string(), "text/plain".to_string())],
            7,
        );

        match response {
            Value::Struct { name, fields } => {
                assert_eq!(name, "Response");
                let time_ms = fields
                    .iter()
                    .find(|(field, _)| field == "time_ms")
                    .map(|(_, value)| value);
                assert!(
                    time_ms.is_some(),
                    "Response must include declared time_ms field"
                );
                assert!(
                    matches!(time_ms.unwrap(), Value::Int(ms) if *ms == 7),
                    "time_ms should preserve elapsed milliseconds as an integer"
                );
            }
            other => panic!("expected Response struct, got {other:?}"),
        }
    }

    #[test]
    fn response_value_uses_declared_bytes_body_and_text_methods() {
        let response = build_response_value(
            200,
            b"{\"ok\":true}".to_vec(),
            "https://example.test/data",
            vec![],
            3,
        );

        match &response {
            Value::Struct { name, fields } => {
                assert_eq!(name, "Response");
                let body = fields
                    .iter()
                    .find(|(field, _)| field == "body")
                    .map(|(_, value)| value)
                    .expect("Response must include body");
                assert!(
                    matches!(body, Value::Bytes(bytes) if bytes == b"{\"ok\":true}"),
                    "Response.body must match stdlib/http.tl Bytes declaration"
                );
            }
            other => panic!("expected Response struct, got {other:?}"),
        }

        let text = crate::stdlib::dispatch_method(&response, "text", vec![])
            .expect("Response.text should dispatch through top-level stdlib router")
            .expect("Response.text should decode UTF-8 bytes");
        assert!(matches!(text, Value::String(ref s) if s == "{\"ok\":true}"));

        let json = crate::stdlib::dispatch_method(&response, "json", vec![])
            .expect("Response.json should dispatch through top-level stdlib router")
            .expect("Response.json should return a Result-like value");
        assert!(
            matches!(json, Value::Ok(inner) if matches!(*inner, Value::String(ref s) if s == "{\"ok\":true}"))
        );
    }
}
