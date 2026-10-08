//! Standard library: `tallow.modisoft_insights` — owner-authorized Modisoft
//! Insights connector (fail-closed shell).
//!
//! Pinned auth contract (a2_autharch REPORT §1.1/§2.1, wave9 2026-09-05):
//! `POST https://insightsbackn.modisoft.com/account-service/api/login` with
//! JSON `{"username","password"}` -> 200 `{isSuccess:true,
//! value:{authToken,...}}`; 401 on bad creds. Every data call carries
//! `Authorization: Bearer <authToken>`; token life 5 h; MFA absent. The SPA
//! keeps the token in JS cookies; this module keeps it in an in-memory store.
//!
//! Hard constraints (plan §1): (1) login/fetch/logout refuse with
//! `modisoft_insights:unauthorized: store <cc>:<sid> not in owned-stores
//! registry` unless the store is in the loaded registry — checked BEFORE the
//! secrets file is touched or any socket opens; (2) credentials come only from
//! a 0600-enforced secrets file, inside login() only — never on a `Value`,
//! never returned, never in error strings; (3) fetch is GET-only with a service
//! prefix allowlist and urlencoded params; (4) sessions are in-memory only,
//! keyed (client_code, store_id).
//!
//! Paths: registry = env `TALLOW_OWNED_STORES` else
//! `~/.config/tallow/owned_stores.json`; secrets = env
//! `TALLOW_MODISOFT_SECRETS` else `~/.config/tallow/modisoft_insights.secrets.json`.
//! Base URL env override `TALLOW_MODISOFT_INSIGHTS_BASE` (re-pin point + lets
//! the offline tests point at an unroutable host).
//!
//! Error prefixes (stable for `.tl` matching): `modisoft_insights:unauthorized:`
//! · `registry:` · `secrets:` · `not_logged_in:` · `param:` · `http:<code>:`
//! · `net:` · `login:`.

use super::StdlibResult;
use crate::interp::Value;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

// ── Contract constants (one-line-edit re-pin points) ──────────────────────

const DEFAULT_BASE: &str = "https://insightsbackn.modisoft.com";
const LOGIN_PATH: &str = "/account-service/api/login";
/// GET-only allowlist for `fetch()`. New data routes become fetchable by
/// adding their service prefix here (one-line edit).
const ALLOWED_FETCH_PREFIXES: &[&str] = &[
    "/account-service/",
    "/reports-service/",
    "/fuel-service/",
    "/bank-service/",
];
const DEFAULT_REGISTRY_PATH: &str = "~/.config/tallow/owned_stores.json";
const DEFAULT_SECRETS_PATH: &str = "~/.config/tallow/modisoft_insights.secrets.json";
const UA: &str = "tallow-modisoft-insights/0.1 (owner-authorized, registry-gated)";

// ── Module-private state ──────────────────────────────────────────────────

#[derive(Clone, Debug)]
struct OwnedStore {
    client_code: i64,
    store_id: i64,
    display_name: String,
    owner_note: String,
}

/// Owned-stores registry snapshot (load_registry). The ONLY universe the
/// connector will ever authenticate against.
static REGISTRY: Mutex<Vec<OwnedStore>> = Mutex::new(Vec::new());
/// In-memory auth tokens keyed (client_code, store_id). Never persisted.
static SESSIONS: LazyLock<Mutex<HashMap<(i64, i64), String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
/// Test-injectable base URL (see api_base).
static BASE_OVERRIDE: Mutex<Option<String>> = Mutex::new(None);
/// Test-injectable secrets path (see secrets_path).
static SECRETS_OVERRIDE: Mutex<Option<String>> = Mutex::new(None);

// ── Dispatch ──────────────────────────────────────────────────────────────

pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "load_registry" => Some(load_registry(args)),
        "is_owned" => Some(is_owned(args)),
        "owned_stores" => Some(owned_stores(args)),
        "login" => Some(login(args)),
        "logged_in" => Some(logged_in(args)),
        "fetch" => Some(fetch(args)),
        "logout" => Some(logout(args)),
        _ => None,
    }
}

pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

pub fn is_known_function(function: &str) -> bool {
    matches!(
        function,
        "load_registry" | "is_owned" | "owned_stores" | "login" | "logged_in" | "fetch" | "logout"
    )
}

// ── Owned-stores registry ─────────────────────────────────────────────────

/// `load_registry(path: String?) -> Int`. Loads/replaces the registry; nil
/// path -> `TALLOW_OWNED_STORES` -> default. Returns owned-store count.
fn load_registry(args: Vec<Value>) -> StdlibResult {
    let explicit = match args.first() {
        None | Some(Value::Nil) => None,
        Some(Value::String(s)) => Some(s.clone()),
        Some(_) => {
            return Err(
                "modisoft_insights:param: load_registry path must be a String or nil".to_string(),
            )
        }
    };
    let p = match explicit {
        Some(s) => expand_home(&s),
        None => registry_path(),
    };
    let raw = std::fs::read_to_string(&p)
        .map_err(|e| format!("modisoft_insights:registry: cannot read registry file '{p}': {e}"))?;
    let json: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|e| format!("modisoft_insights:registry: '{p}' is not valid JSON: {e}"))?;
    let arr = json
        .get("stores")
        .and_then(|v| v.as_array())
        .ok_or_else(|| format!("modisoft_insights:registry: '{p}' is missing the \"stores\" array"))?;
    let mut stores: Vec<OwnedStore> = Vec::with_capacity(arr.len());
    for (i, row) in arr.iter().enumerate() {
        let client_code = row.get("client_code").and_then(|v| v.as_i64()).ok_or_else(|| {
            format!("modisoft_insights:registry: '{p}' stores[{i}]: client_code must be an integer")
        })?;
        let store_id = row.get("store_id").and_then(|v| v.as_i64()).ok_or_else(|| {
            format!("modisoft_insights:registry: '{p}' stores[{i}]: store_id must be an integer")
        })?;
        let display_name = row
            .get("display_name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let owner_note = row
            .get("owner_note")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        stores.push(OwnedStore {
            client_code,
            store_id,
            display_name,
            owner_note,
        });
    }
    let count = stores.len();
    *REGISTRY.lock().unwrap() = stores;
    Ok(Value::Int(count as i128))
}

/// Pure registry membership test (no I/O, no auth).
fn store_is_owned(cc: i64, sid: i64) -> bool {
    REGISTRY
        .lock()
        .unwrap()
        .iter()
        .any(|s| s.client_code == cc && s.store_id == sid)
}

/// GATE 1 (fail-closed): every credentialed entry point calls this FIRST —
/// before secrets read, before any socket. Unowned store -> Err, zero I/O.
fn ensure_owned(cc: i64, sid: i64) -> Result<(), String> {
    if store_is_owned(cc, sid) {
        Ok(())
    } else {
        Err(format!(
            "modisoft_insights:unauthorized: store {cc}:{sid} not in owned-stores registry (load_registry() first)"
        ))
    }
}

/// `is_owned(client_code: Int, store_id: Int) -> Bool`
fn is_owned(args: Vec<Value>) -> StdlibResult {
    let cc = extract_store_key(&args, 0, "client_code")?;
    let sid = extract_store_key(&args, 1, "store_id")?;
    Ok(Value::Bool(store_is_owned(cc, sid)))
}

/// `owned_stores() -> [Map]`: `{client_code, store_id, display_name,
/// owner_note}` rows from the registry only — never credential material.
fn owned_stores(args: Vec<Value>) -> StdlibResult {
    let _ = args;
    let snap = REGISTRY.lock().unwrap().clone();
    let list: Vec<Value> = snap
        .iter()
        .map(|s| {
            Value::Map(vec![
                (
                    Value::String("client_code".to_string()),
                    Value::Int(s.client_code as i128),
                ),
                (
                    Value::String("store_id".to_string()),
                    Value::Int(s.store_id as i128),
                ),
                (
                    Value::String("display_name".to_string()),
                    Value::String(s.display_name.clone()),
                ),
                (
                    Value::String("owner_note".to_string()),
                    Value::String(s.owner_note.clone()),
                ),
            ])
        })
        .collect();
    Ok(Value::Array(list))
}

// ── Secrets (0600-enforced; read only inside login) ───────────────────────

#[derive(Debug)]
struct StoreCredentials {
    username: String,
    password: String,
}

/// Refuse when any group/other permission bit is set (looser than 0600).
/// Error names file + fix, never credential material.
#[cfg(unix)]
fn check_secrets_permissions(path: &str) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let meta = std::fs::metadata(path)
        .map_err(|e| format!("modisoft_insights:secrets: cannot stat '{path}': {e}"))?;
    let mode = meta.permissions().mode() & 0o777;
    if (mode & 0o077) != 0 {
        return Err(format!(
            "modisoft_insights:secrets: '{path}' has mode {mode:03o}; refusing (must be 0600 — run: chmod 600 {path})"
        ));
    }
    Ok(())
}

#[cfg(not(unix))]
fn check_secrets_permissions(_path: &str) -> Result<(), String> {
    Ok(())
}

/// Secrets path: test override -> `TALLOW_MODISOFT_SECRETS` -> default.
fn secrets_path() -> String {
    if let Some(p) = SECRETS_OVERRIDE.lock().unwrap().clone() {
        return p;
    }
    match std::env::var("TALLOW_MODISOFT_SECRETS") {
        Ok(p) => expand_home(&p),
        Err(_) => expand_home(DEFAULT_SECRETS_PATH),
    }
}

/// Read the 0600-enforced secrets entry for exactly one store (login() only).
/// Credentials live for the duration of the login POST, then drop — they never
/// touch a `Value` and never appear in a returned error.
fn load_credentials(cc: i64, sid: i64) -> Result<StoreCredentials, String> {
    let p = secrets_path();
    check_secrets_permissions(&p)?;
    let raw = std::fs::read_to_string(&p)
        .map_err(|e| format!("modisoft_insights:secrets: cannot read secrets file '{p}': {e}"))?;
    let json: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|e| format!("modisoft_insights:secrets: '{p}' is not valid JSON: {e}"))?;
    let stores = json
        .get("stores")
        .and_then(|v| v.as_object())
        .ok_or_else(|| format!("modisoft_insights:secrets: '{p}' is missing the \"stores\" object"))?;
    let key = format!("{cc}:{sid}");
    let entry = stores.get(&key).ok_or_else(|| {
        format!(
            "modisoft_insights:secrets: no credentials entry for store {cc}:{sid} in '{p}' (add under \"stores\" -> \"{cc}:{sid}\")"
        )
    })?;
    let username = entry
        .get("username")
        .and_then(|v| v.as_str())
        .ok_or_else(|| {
            format!("modisoft_insights:secrets: entry '{key}' must have a string \"username\"")
        })?
        .to_string();
    let password = entry
        .get("password")
        .and_then(|v| v.as_str())
        .ok_or_else(|| {
            format!("modisoft_insights:secrets: entry '{key}' must have a string \"password\"")
        })?
        .to_string();
    Ok(StoreCredentials { username, password })
}

// ── Session store (in-memory, keyed (cc, sid)) ────────────────────────────

fn session_get(cc: i64, sid: i64) -> Option<String> {
    SESSIONS.lock().unwrap().get(&(cc, sid)).cloned()
}

fn session_set(cc: i64, sid: i64, token: String) {
    SESSIONS.lock().unwrap().insert((cc, sid), token);
}

fn session_remove(cc: i64, sid: i64) {
    SESSIONS.lock().unwrap().remove(&(cc, sid));
}

// ── login / logged_in / fetch / logout ────────────────────────────────────

/// `login(client_code: Int, store_id: Int) -> Bool`. Gate order: (1) owned-
/// stores registry check BEFORE secrets read / any socket; (2) 0600-enforced
/// secrets read for this store; (3) POST `{base}/account-service/api/login`
/// with JSON `{"username","password"}`; (4) on `isSuccess:true` +
/// `value.authToken` store the token in memory and return true. HTTP 401 ->
/// false (never the reason). Any failure clears a stale session.
fn login(args: Vec<Value>) -> StdlibResult {
    let cc = extract_store_key(&args, 0, "client_code")?;
    let sid = extract_store_key(&args, 1, "store_id")?;

    // GATE 1 — ownership before secrets read / socket.
    ensure_owned(cc, sid)?;

    // GATE 2 — credentials only from the 0600 secrets file, this store only.
    let creds = load_credentials(cc, sid)?;

    let url = format!("{}{}", api_base(), LOGIN_PATH);
    // Credentials exist only in this transient Rust-side JSON string, never in
    // Value space; dropped as soon as the request is sent.
    let body =
        serde_json::json!({ "username": creds.username, "password": creds.password }).to_string();

    match ureq::post(&url)
        .header("Content-Type", "application/json")
        .header("User-Agent", UA)
        .send(body.as_bytes())
    {
        Ok(resp) => {
            let text = resp
                .into_body()
                .read_to_string()
                .map_err(|e| format!("modisoft_insights:net: reading login response: {e}"))?;
            match login_token_from_body(&text) {
                Some(token) => {
                    session_set(cc, sid, token);
                    Ok(Value::Bool(true))
                }
                None => {
                    session_remove(cc, sid);
                    Err(
                        "modisoft_insights:login: rejected (isSuccess=false or authToken missing); check credentials"
                            .to_string(),
                    )
                }
            }
        }
        // 401 = bad credentials: SPA clears the session; we return false.
        Err(ureq::Error::StatusCode(401)) => {
            session_remove(cc, sid);
            Ok(Value::Bool(false))
        }
        Err(ureq::Error::StatusCode(code)) => {
            session_remove(cc, sid);
            Err(format!("modisoft_insights:http:{code}: login failed"))
        }
        Err(e) => Err(format!("modisoft_insights:net: login request failed: {e}")),
    }
}

/// Extract `value.authToken` from the pinned login response shape
/// (`{isSuccess:true, value:{authToken,...}}`).
fn login_token_from_body(text: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    if v.get("isSuccess").and_then(|b| b.as_bool()) != Some(true) {
        return None;
    }
    let token = v.get("value")?.get("authToken")?.as_str()?;
    if token.is_empty() {
        None
    } else {
        Some(token.to_string())
    }
}

/// `logged_in(client_code: Int, store_id: Int) -> Bool`: owned AND an in-memory
/// token is held (pure check, no network, no secrets I/O).
fn logged_in(args: Vec<Value>) -> StdlibResult {
    let cc = extract_store_key(&args, 0, "client_code")?;
    let sid = extract_store_key(&args, 1, "store_id")?;
    Ok(Value::Bool(
        store_is_owned(cc, sid) && session_get(cc, sid).is_some(),
    ))
}

/// `fetch(client_code: Int, store_id: Int, path: String, params: Map) -> String`.
/// Gate order: (1) registry check FIRST (no secrets, no socket); (2) in-memory
/// session for this exact store (login() first); (3) path allowlist +
/// traversal/query-injection validation; (4) params joined `k=v&...` with
/// urlencoding; (5) one GET with `Authorization: Bearer <token>`, returning the
/// raw JSON body. 401 clears the session (5 h token life).
fn fetch(args: Vec<Value>) -> StdlibResult {
    let cc = extract_store_key(&args, 0, "client_code")?;
    let sid = extract_store_key(&args, 1, "store_id")?;
    let path = extract_string_arg(&args, 2, "path")?;
    let params = match args.get(3) {
        None | Some(Value::Nil) => Value::Nil,
        Some(v) => v.clone(),
    };

    // GATE 1 — ownership before anything else.
    ensure_owned(cc, sid)?;

    // GATE 2 — this exact store must hold a session.
    let token = session_get(cc, sid).ok_or_else(|| {
        format!(
            "modisoft_insights:not_logged_in: store {cc}:{sid} has no session; call login({cc},{sid}) first"
        )
    })?;

    // GATE 3 — path allowlist, no traversal, no query injection.
    validate_fetch_path(&path)?;

    let qs = encode_params(&params)?;
    let url = if qs.is_empty() {
        format!("{}{}", api_base(), path)
    } else {
        format!("{}{}?{}", api_base(), path, qs)
    };

    match ureq::get(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .header("User-Agent", UA)
        .call()
    {
        Ok(resp) => {
            let text = resp
                .into_body()
                .read_to_string()
                .map_err(|e| format!("modisoft_insights:net: reading response: {e}"))?;
            Ok(Value::String(text))
        }
        Err(ureq::Error::StatusCode(401)) => {
            session_remove(cc, sid);
            Err(format!(
                "modisoft_insights:http:401: session expired for store {cc}:{sid}; call login() again"
            ))
        }
        Err(ureq::Error::StatusCode(code)) => {
            Err(format!("modisoft_insights:http:{code}: GET {path} failed"))
        }
        Err(e) => Err(format!("modisoft_insights:net: GET {path} failed: {e}")),
    }
}

/// GET-only path allowlist check. New routes become fetchable by editing
/// `ALLOWED_FETCH_PREFIXES` at the top of this file.
fn validate_fetch_path(path: &str) -> Result<(), String> {
    if !path.starts_with('/') {
        return Err("modisoft_insights:param: path must start with '/'".to_string());
    }
    if !ALLOWED_FETCH_PREFIXES.iter().any(|pfx| path.starts_with(pfx)) {
        return Err(format!(
            "modisoft_insights:param: path '{path}' is not under an allowlisted service prefix {ALLOWED_FETCH_PREFIXES:?}"
        ));
    }
    if path.contains("..") {
        return Err("modisoft_insights:param: path traversal ('..') is not allowed".to_string());
    }
    for bad in ['?', '#', '\r', '\n', ' '] {
        if path.contains(bad) {
            return Err(format!(
                "modisoft_insights:param: path '{path}' contains forbidden character '{bad}'"
            ));
        }
    }
    Ok(())
}

/// Join a `Value::Map` into an urlencoded query string (`k=v&k2=v2`). Keys must
/// be Strings; scalar String/Int/Float/Bool values are urlencoded; Nil entries
/// skipped; anything else -> Err. Caller-supplied values only — never secrets.
fn encode_params(params: &Value) -> Result<String, String> {
    let entries = match params {
        Value::Map(m) => m,
        Value::Nil => return Ok(String::new()),
        _ => {
            return Err(
                "modisoft_insights:param: params must be a Map (or nil for no params)".to_string(),
            )
        }
    };
    let mut parts: Vec<String> = Vec::new();
    for (k, val) in entries {
        let key = match k {
            Value::String(s) => s.clone(),
            _ => return Err("modisoft_insights:param: params keys must be Strings".to_string()),
        };
        if matches!(val, Value::Nil) {
            continue;
        }
        let s = match val {
            Value::String(s) => s.clone(),
            Value::Int(n) => n.to_string(),
            Value::Float(f) => f.to_string(),
            Value::Bool(b) => b.to_string(),
            _ => {
                return Err(format!(
                    "modisoft_insights:param: param '{key}' must be a String/Int/Float/Bool"
                ))
            }
        };
        parts.push(format!(
            "{}={}",
            urlencoding::encode(&key),
            urlencoding::encode(&s)
        ));
    }
    Ok(parts.join("&"))
}

/// `logout(client_code: Int, store_id: Int)`: drops the in-memory token.
/// Registry-gated like every other credentialed entry point.
fn logout(args: Vec<Value>) -> StdlibResult {
    let cc = extract_store_key(&args, 0, "client_code")?;
    let sid = extract_store_key(&args, 1, "store_id")?;
    ensure_owned(cc, sid)?;
    session_remove(cc, sid);
    Ok(Value::Bool(true))
}

// ── Path / env / arg helpers ──────────────────────────────────────────────

/// Base URL: test override -> `TALLOW_MODISOFT_INSIGHTS_BASE` -> default.
fn api_base() -> String {
    if let Some(b) = BASE_OVERRIDE.lock().unwrap().clone() {
        return b;
    }
    std::env::var("TALLOW_MODISOFT_INSIGHTS_BASE").unwrap_or_else(|_| DEFAULT_BASE.to_string())
}

/// Registry path: `TALLOW_OWNED_STORES` -> default.
fn registry_path() -> String {
    match std::env::var("TALLOW_OWNED_STORES") {
        Ok(p) => expand_home(&p),
        Err(_) => expand_home(DEFAULT_REGISTRY_PATH),
    }
}

/// Expand a leading `~/` (or bare `~`) to `$HOME`; deterministic fallback to
/// the literal path when HOME is unset.
fn expand_home(p: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    if p == "~" {
        return if home.is_empty() { ".".to_string() } else { home };
    }
    if let Some(rest) = p.strip_prefix("~/") {
        return if home.is_empty() {
            rest.to_string()
        } else {
            format!("{home}/{rest}")
        };
    }
    p.to_string()
}

/// Extract an Int argument that fits the (i64, i64) session/registry keys.
fn extract_store_key(args: &[Value], idx: usize, name: &str) -> Result<i64, String> {
    match args.get(idx) {
        Some(Value::Int(n)) if *n >= i64::MIN as i128 && *n <= i64::MAX as i128 => Ok(*n as i64),
        Some(Value::Int(_)) => Err(format!("modisoft_insights:param: {name} is out of range")),
        Some(_) => Err(format!("modisoft_insights:param: {name}: expected Int")),
        None => Err(format!(
            "modisoft_insights:param: {name}: missing at index {idx}"
        )),
    }
}

fn extract_string_arg(args: &[Value], idx: usize, name: &str) -> Result<String, String> {
    match args.get(idx) {
        Some(Value::String(s)) => Ok(s.clone()),
        Some(_) => Err(format!("modisoft_insights:param: {name}: expected String")),
        None => Err(format!(
            "modisoft_insights:param: {name}: missing at index {idx}"
        )),
    }
}

#[cfg(test)]
fn set_base_override(b: &str) {
    *BASE_OVERRIDE.lock().unwrap() = Some(b.to_string());
}

#[cfg(test)]
fn set_secrets_override(p: &str) {
    *SECRETS_OVERRIDE.lock().unwrap() = Some(p.to_string());
}

// ── Unit tests (offline: no live network) ─────────────────────────────────

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static SEQ: AtomicUsize = AtomicUsize::new(0);
    /// Serializes tests that mutate the module-global registry/session/override
    /// state so parallel test threads cannot interfere.
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    const PLACEHOLDER_USER: &str = "owner_acct_109490_23";
    const PLACEHOLDER_PASS: &str = "s3cr3t-VALUE-xyz-9f2a";

    fn scratch_dir(name: &str) -> std::path::PathBuf {
        let n = SEQ.fetch_add(1, Ordering::SeqCst);
        let d = std::env::temp_dir().join(format!(
            "tallow_modisoft_insights_{name}_{}_{n}",
            std::process::id()
        ));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn write_mode(path: &std::path::Path, body: &str, mode: u32) {
        std::fs::write(path, body).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    fn registry_body() -> String {
        "{\"stores\":[{\"client_code\":109490,\"store_id\":23,\"display_name\":\"PLACEHOLDER - replace with your own store\",\"owner_note\":\"test fixture\"}]}".to_string()
    }

    fn secrets_body() -> String {
        format!(
            "{{\"stores\":{{\"109490:23\":{{\"username\":\"{PLACEHOLDER_USER}\",\"password\":\"{PLACEHOLDER_PASS}\"}}}}}}"
        )
    }

    fn reset_state() {
        *REGISTRY.lock().unwrap() = Vec::new();
        *SESSIONS.lock().unwrap() = HashMap::new();
        *BASE_OVERRIDE.lock().unwrap() = None;
        *SECRETS_OVERRIDE.lock().unwrap() = None;
    }

    fn collect_ints(v: &Value, out: &mut Vec<i64>) {
        match v {
            Value::Int(i) => out.push((*i) as i64),
            Value::Array(a) => {
                for x in a {
                    collect_ints(x, out);
                }
            }
            Value::Map(m) => {
                for (_, x) in m {
                    collect_ints(x, out);
                }
            }
            _ => {}
        }
    }

    /// Every String reachable in a Value tree (leakage test helper).
    fn collect_strings(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::String(s) => out.push(s.clone()),
            Value::Array(a) => {
                for x in a {
                    collect_strings(x, out);
                }
            }
            Value::Map(m) => {
                for (k, x) in m {
                    if let Value::String(ks) = k {
                        out.push(ks.clone());
                    }
                    collect_strings(x, out);
                }
            }
            _ => {}
        }
    }

    fn load_registry_file(p: &std::path::Path) {
        dispatch(
            "load_registry",
            vec![Value::String(p.to_str().unwrap().to_string())],
        )
        .unwrap()
        .unwrap();
    }

    /// Setup used by several tests: unroutable base + registry + 0600 secrets.
    fn setup(name: &str) -> std::path::PathBuf {
        reset_state();
        set_base_override("http://127.0.0.1:1"); // unroutable: proves gate ordering
        let dir = scratch_dir(name);
        let reg = dir.join("owned_stores.json");
        write_mode(&reg, &registry_body(), 0o600);
        let sec = dir.join("secrets.json");
        write_mode(&sec, &secrets_body(), 0o600);
        set_secrets_override(sec.to_str().unwrap());
        load_registry_file(&reg);
        dir
    }

    #[test]
    fn gate_fires_before_transport_for_unlisted_store() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        setup("gate");
        // login()/fetch()/logout() for an UNLISTED store must return the
        // unauthorized registry error — base is unroutable, so any socket
        // attempt would surface as a net error instead.
        let err = dispatch("login", vec![Value::Int(777), Value::Int(9)])
            .unwrap()
            .unwrap_err();
        assert!(err.starts_with("modisoft_insights:unauthorized:"), "got: {err}");
        assert!(err.contains("777:9") && err.contains("not in owned-stores registry"));
        let err = dispatch(
            "fetch",
            vec![
                Value::Int(777),
                Value::Int(9),
                Value::String("/account-service/api/menu-items".to_string()),
                Value::Nil,
            ],
        )
        .unwrap()
        .unwrap_err();
        assert!(err.starts_with("modisoft_insights:unauthorized:"));
        let err = dispatch("logout", vec![Value::Int(777), Value::Int(9)])
            .unwrap()
            .unwrap_err();
        assert!(err.starts_with("modisoft_insights:unauthorized:"));
        assert!(session_get(777, 9).is_none());
    }

    #[test]
    fn listed_store_passes_gate_then_reaches_transport() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        setup("listed");
        // Owned + valid 0600 secrets, so the error must come from the transport
        // attempt against the unroutable base — proving gate + secrets ran
        // first, and proving credentials never leak into the error.
        let err = dispatch("login", vec![Value::Int(109490), Value::Int(23)])
            .unwrap()
            .unwrap_err();
        assert!(!err.starts_with("modisoft_insights:unauthorized:"), "got: {err}");
        assert!(!err.starts_with("modisoft_insights:secrets:"), "got: {err}");
        assert!(
            err.starts_with("modisoft_insights:net:")
                || err.starts_with("modisoft_insights:http:")
                || err.starts_with("modisoft_insights:login:"),
            "expected transport/login-class error, got: {err}"
        );
        assert!(!err.contains(PLACEHOLDER_USER) && !err.contains(PLACEHOLDER_PASS));
        assert!(!session_get(109490, 23).is_some());
    }

    #[test]
    fn secrets_0644_refused_and_0600_accepted() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        reset_state();
        let sec = scratch_dir("perms").join("secrets.json");
        write_mode(&sec, &secrets_body(), 0o644);
        let err = check_secrets_permissions(sec.to_str().unwrap()).unwrap_err();
        assert!(err.starts_with("modisoft_insights:secrets:"));
        assert!(err.contains("0600"));
        std::fs::set_permissions(&sec, std::fs::Permissions::from_mode(0o600)).unwrap();
        check_secrets_permissions(sec.to_str().unwrap()).unwrap();
    }

    #[test]
    fn missing_store_key_error_carries_no_credential_material() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        setup("missing_key");
        assert_eq!(load_credentials(109490, 23).unwrap().username, PLACEHOLDER_USER);
        let err = load_credentials(999, 1).unwrap_err();
        assert!(err.contains("999:1"), "err should name the store key: {err}");
        assert!(
            !err.contains(PLACEHOLDER_USER) && !err.contains(PLACEHOLDER_PASS),
            "error leaked credential material: {err}"
        );
    }

    #[test]
    fn credentials_never_reach_value_space() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        setup("value_space");
        let stores = dispatch("owned_stores", vec![]).unwrap().unwrap();
        let mut strings = Vec::new();
        collect_strings(&stores, &mut strings);
        // Owned-store ids are Ints, not Strings — verify them via int collection.
        let mut ints = Vec::new();
        collect_ints(&stores, &mut ints);
        assert!(
            ints.contains(&109490) && ints.contains(&23),
            "owned store keys missing from owned_stores() output: {ints:?}"
        );
        for s in &strings {
            assert!(
                !s.contains(PLACEHOLDER_USER) && !s.contains(PLACEHOLDER_PASS),
                "credential material leaked into Value space: {s}"
            );
        }
        assert!(matches!(
            dispatch("is_owned", vec![Value::Int(109490), Value::Int(23)])
                .unwrap()
                .unwrap(),
            Value::Bool(true)
        ));
        assert!(matches!(
            dispatch("is_owned", vec![Value::Int(999), Value::Int(1)])
                .unwrap()
                .unwrap(),
            Value::Bool(false)
        ));
    }

    #[test]
    fn fetch_path_allowlist_and_param_encoding() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        setup("fetch_gates");
        // Owned but not logged in -> not_logged_in (no transport).
        let err = dispatch(
            "fetch",
            vec![
                Value::Int(109490),
                Value::Int(23),
                Value::String("/account-service/api/menu-items".to_string()),
                Value::Nil,
            ],
        )
        .unwrap()
        .unwrap_err();
        assert!(err.starts_with("modisoft_insights:not_logged_in:"));
        // Seeded session + allowlisted GET reaches transport (net error class).
        session_set(109490, 23, "test-token-abc".to_string());
        let err = dispatch(
            "fetch",
            vec![
                Value::Int(109490),
                Value::Int(23),
                Value::String("/reports-service/api/business-types".to_string()),
                Value::Nil,
            ],
        )
        .unwrap()
        .unwrap_err();
        assert!(
            err.starts_with("modisoft_insights:net:")
                || err.starts_with("modisoft_insights:http:"),
            "allowlisted path/params rejected or gate misfired: {err}"
        );
        // Path allowlist rejections.
        for bad in [
            "/etc/passwd",
            "/account-service/../secrets",
            "/account-service/api/x?y=1",
            "/account-service/api/x#frag",
            "/account-service/api/x y",
            "account-service/api/noslash",
        ] {
            let err = dispatch(
                "fetch",
                vec![
                    Value::Int(109490),
                    Value::Int(23),
                    Value::String(bad.to_string()),
                    Value::Nil,
                ],
            )
            .unwrap()
            .unwrap_err();
            assert!(
                err.starts_with("modisoft_insights:param:"),
                "path '{bad}' was not rejected: {err}"
            );
        }
        // Params encode with urlencoding (no raw ?, &, =, or spaces injected).
        let params = Value::Map(vec![
            (Value::String("client_code".to_string()), Value::Int(109490)),
            (Value::String("store_id".to_string()), Value::Int(23)),
            (
                Value::String("q".to_string()),
                Value::String("a b&c=d".to_string()),
            ),
        ]);
        assert_eq!(encode_params(&params).unwrap(), "client_code=109490&store_id=23&q=a%20b%26c%3Dd");
        // logout drops the session.
        dispatch("logout", vec![Value::Int(109490), Value::Int(23)])
            .unwrap()
            .unwrap();
        assert!(session_get(109490, 23).is_none());
    }
}
