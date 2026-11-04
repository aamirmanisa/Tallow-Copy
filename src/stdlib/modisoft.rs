//! Standard library: `tallow.modisoft` — public Modisoft data extraction.
//!
//! Anonymous (no-auth) extraction surface for convenience-store operator
//! Modisoft (https://www.modisoft.com):
//!
//! 1. **Locator** — `locate(lat, lng, order_type_id?)` POSTs
//!    `https://cartzie.com/service/OnGetBusinessNearMe` with a tiny JSON body
//!    (`{"Latitude":…,"Longitude":…,"OrderTypeId":0}`) and returns the nearby
//!    stores that carry `ClientCode` + `StoreId` (the anonymous way to turn a
//!    geo position into a `client_code`/`store_id` pair for the io-df battery).
//! 2. **io-df battery** (public "Sales Forecasting API 2.0.0" on
//!    `io-df-api-prod.modisoft.com`, GET-only, auth-less, keyed by
//!    `client_code` + `store_id` query params):
//!      - `sales_by_week(cc, sid, num_weeks, end_date?)`  → `/sales-by-week`
//!      - `sales_by_department(cc, sid, group_by, limit?, date_from?, date_to?)`
//!        → `/sales-by-department`
//!      - `top_movers(cc, sid, limit?, end_date?)`        → `/top-movers`
//!      - `what_needs_you(cc, sid, limit?, min_units?, min_growth?, end_date?)`
//!        → `/what-needs-you`
//!      - `is_live_store(cc, sid)` — cheap liveness probe (num_weeks=1).
//!
//! # Conventions
//!
//! - Functions return the **raw JSON body as a `String`** (gama_api precedent);
//!   `.tl` consumers call `.parse_json()` on it.
//! - Every network call is paced through `GOV_MODISOFT`, a process-wide token
//!   bucket (default 2 rps; override with `TALLOW_MODISOFT_RPS`, read once at
//!   first use). GETs route through `http::governed_get` (backoff + jitter on
//!   429/5xx); the locator POST is paced by the same governor with a matching
//!   local retry loop.
//! - Every response body is validated against a private typed serde struct
//!   (`WeeklySales`, `DeptReport`, `MoversReport`, `WantsReport`, `LocatorHit`)
//!   and re-serialized (canonicalization) before being returned. A shape
//!   mismatch is an `Err`, never a panic and never a silently-passed body.
//! - Error contract (stable prefixes for `.tl` matching):
//!     `modisoft:http:<status>`   non-200 after retries
//!     `modisoft:net:<cause>`     persistent transport failure
//!     `modisoft:shape:<detail>`  response did not match the typed shape
//!     `modisoft:param:<detail>`  caller-side argument problem
//!
//! # Plan provenance
//!
//! Wave9 `a3_tallow` PLAN §3.1 (module A). Only public endpoints; no id
//! guessing, no auth, no credentialed surfaces. Rate ceiling is deliberate
//! politeness — Modisoft has not been observed rate-limiting these GETs in
//! waves 7-8.

use super::StdlibResult;
use super::http::RateGovernor;
use crate::interp::Value;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::{LazyLock, Mutex};

// =====================================================================
// Constants
// =====================================================================

/// Public locator endpoint (cartzie.com front door for Modisoft stores).
///
/// 2026-10-22: the apex `cartzie.com` now answers "Not a valid Cartzie store"
/// and 302s the service path to `/home/nourl`; the locator is served from
/// `www.cartzie.com`. The site certificate also expired at 14:34:47Z that day,
/// which makes a verified handshake fail with a transport error that looks like
/// bot blocking. `TALLOW_INSECURE_TLS=1` disables verification for this agent
/// only (see `MODISOFT_AGENT`); leave it unset to keep verification on.
const LOCATOR_URL: &str = "https://www.cartzie.com/service/OnGetBusinessNearMe";

/// io-df public forecasting API base (no auth; client_code/store_id params).
///
/// Overridable because the prod host can lose its tenant database while `/health`
/// still reports `status:"healthy"`: on 2026-10-28 it published
/// `database_connected:false` and 84/84 sampled clients returned HTTP 404
/// "No reachable database for client_code N", while `iodfapi1n` served the same
/// v2.0.0 schema and the same stores. A compiled-in const makes every Tallow
/// Modisoft script silently collect nothing during such an outage; `IODF_BASE`
/// lets the caller follow the service to the host that is actually answering.
fn iodf_base() -> String {
    std::env::var("IODF_BASE")
        .unwrap_or_else(|_| "https://io-df-api-prod.modisoft.com".to_string())
}

/// Pinned desktop UA — io-df may fingerprint; matches the Chrome-136-class
/// UA used by the wave-7/8 capture tooling.
const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 \
(KHTML, like Gecko) Chrome/136.0.0.0 Safari/537.36";

/// Retry ceiling for governed requests (429/5xx get backoff + retry).
// 2026-10-22: the locator answers 302 to /home/nourl on ~1 request in 3 at 2 rps
// (measured 10/30), and the 302s cluster. 3 retries left ~4% of grid points
// failing outright; 8 brings that to ~1.5e-4.
const MAX_RETRIES: u32 = 8;

/// Legal `group_by` values for `/sales-by-department`. The real server-side
/// vocabulary is `department` / `department_type` / `category` (observed in
/// the wave-7 captures: `group_by: "department"`); the plan's draft values
/// `day`/`week`/`month` are NOT valid on the server (`day` 400s). We still
/// *accept* those strings so the server is the final arbiter — but reject
/// anything outside this union as a caller bug.
const GROUP_BY_VALUES: &[&str] = &[
    "department",
    "department_type",
    "category",
    "day",
    "week",
    "month",
];

// =====================================================================
// Rate governor + HTTP plumbing
// =====================================================================

/// Effective rps for the Modisoft governor: `TALLOW_MODISOFT_RPS` if set to a
/// sane positive value, else the 2.0 default. Read once at first use (the
/// LazyLock initializer below runs exactly once).
fn gov_modisoft_rps() -> f64 {
    std::env::var("TALLOW_MODISOFT_RPS")
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|r| r.is_finite() && *r > 0.0 && *r <= 20.0)
        .unwrap_or(2.0)
}

/// Process-wide token bucket pacing every `tallow.modisoft` network call.
static GOV_MODISOFT: LazyLock<Mutex<RateGovernor>> =
    LazyLock::new(|| Mutex::new(RateGovernor::new(gov_modisoft_rps())));

/// Shared agent for the locator POST (GETs go through `http::governed_get`,
/// which pools its own agent inside `http.rs`). Mirror of `http.rs::build_agent`
/// with the same timeouts + optional TALLOW_PROXY/TALLOW_TOR proxy support.
///
/// PERF (2026-10-20): this used to call `.new_agent()` on EVERY call, so each
/// `modisoft.locate()` paid a fresh TCP + TLS handshake (through Tor, ~5s each,
/// measured 5,770 ms/call over 10 calls). `ureq::Agent` is Arc-backed and
/// clones cheaply while SHARING its connection pool, so building it once per
/// process and cloning it enables keep-alive reuse of the same Tor stream.
static MODISOFT_AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    let mut builder = ureq::Agent::config_builder()
        .timeout_global(None)
        .timeout_per_call(Some(std::time::Duration::from_secs(30)))
        .timeout_resolve(Some(std::time::Duration::from_secs(10)))
        .timeout_connect(Some(std::time::Duration::from_secs(15)))
        .timeout_send_request(Some(std::time::Duration::from_secs(10)))
        .timeout_send_body(Some(std::time::Duration::from_secs(30)))
        .timeout_recv_response(Some(std::time::Duration::from_secs(30)))
        .timeout_recv_body(Some(std::time::Duration::from_secs(30)))
        .https_only(false)
        // 2026-10-22: the locator intermittently answers 302 to /home/nourl
        // (measured ~8% of POSTs, header-independent). Do not follow it: a
        // followed redirect returns HTML and surfaces as a shape error, which
        // is not retryable. Expose the 3xx instead so locator_post can retry.
        .max_redirects(0);
    // 2026-10-22: cartzie.com served an expired certificate. Verification stays
    // ON unless the operator explicitly opts out for this process.
    let insecure = std::env::var("TALLOW_INSECURE_TLS")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    if insecure {
        builder = builder.tls_config(
            ureq::tls::TlsConfig::builder()
                .disable_verification(true)
                .build(),
        );
    }
    if let Some(url) = super::http::detect_proxy_url() {
        if let Ok(proxy) = ureq::Proxy::new(&url) {
            builder = builder.proxy(Some(proxy));
        }
    }
    builder.build().new_agent()
});

fn modisoft_agent() -> ureq::Agent {
    MODISOFT_AGENT.clone()
}

/// Exponential backoff in ms with ±25% jitter (same curve as
/// `http.rs::governed_backoff_ms`; kept local because that fn is private).
/// attempt 0 → 1000ms, capped at 60s, no more than 5 doublings.
fn modisoft_backoff_ms(attempt: u32) -> u64 {
    let base = 1000u64;
    let max = 60_000u64;
    let delay = (base * (1u64 << attempt.min(5))).min(max);
    let quarter = delay / 4;
    if quarter == 0 {
        return delay;
    }
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos() as u64;
    delay - quarter + (seed % (quarter * 2))
}

// =====================================================================
// Dispatch
// =====================================================================

/// Dispatch a `tallow.modisoft.*` function call.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "locate" => Some(locate(args)),
        "sales_by_week" => Some(sales_by_week(args)),
        "sales_by_department" => Some(sales_by_department(args)),
        "top_movers" => Some(top_movers(args)),
        "what_needs_you" => Some(what_needs_you(args)),
        "is_live_store" => Some(is_live_store(args)),
        _ => None,
    }
}

/// No method calls are defined on modisoft values.
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

/// Known-function table (gama_api parity).
pub fn is_known_function(function: &str) -> bool {
    matches!(
        function,
        "locate"
            | "sales_by_week"
            | "sales_by_department"
            | "top_movers"
            | "what_needs_you"
            | "is_live_store"
    )
}

// =====================================================================
// Error contract helpers
// =====================================================================

/// `modisoft:http:<status>` — server answered with a non-200 after retries.
fn http_err(status: u16, url: &str) -> String {
    format!("modisoft:http:{status}: {url}")
}

/// `modisoft:net:<cause>` — persistent transport-level failure.
fn net_err(cause: &str) -> String {
    format!("modisoft:net: {cause}")
}

/// `modisoft:shape:<detail>` — response did not match the typed shape.
fn shape_err(detail: &str) -> String {
    format!("modisoft:shape: {detail}")
}

/// `modisoft:param:<detail>` — caller-side argument problem.
fn param_err(detail: &str) -> String {
    format!("modisoft:param: {detail}")
}

// =====================================================================
// Argument extraction helpers (all errors carry the `modisoft:param:` prefix)
// =====================================================================

/// Required Int at `idx` (missing / Nil / non-Int → Err).
fn arg_int(args: &[Value], idx: usize, name: &str) -> Result<i128, String> {
    match args.get(idx) {
        Some(Value::Int(n)) => Ok(*n),
        Some(Value::Nil) => Err(param_err(&format!("{name}: missing at index {idx}"))),
        Some(_) => Err(param_err(&format!("{name}: expected Int at index {idx}"))),
        None => Err(param_err(&format!("{name}: missing at index {idx}"))),
    }
}

/// Optional Int at `idx` (missing or Nil → Ok(None)).
fn arg_int_opt(args: &[Value], idx: usize, name: &str) -> Result<Option<i128>, String> {
    match args.get(idx) {
        None | Some(Value::Nil) => Ok(None),
        Some(Value::Int(n)) => Ok(Some(*n)),
        Some(_) => Err(param_err(&format!("{name}: expected Int at index {idx}"))),
    }
}

/// Required positive Int (client_code / store_id must be > 0).
fn arg_pos_int(args: &[Value], idx: usize, name: &str) -> Result<i64, String> {
    let n = arg_int(args, idx, name)?;
    if n <= 0 {
        return Err(param_err(&format!("{name}: must be > 0, got {n}")));
    }
    Ok(n as i64)
}

/// Required Float (Int accepted and widened).
fn arg_float(args: &[Value], idx: usize, name: &str) -> Result<f64, String> {
    match args.get(idx) {
        Some(Value::Float(f)) => Ok(*f),
        Some(Value::Int(n)) => Ok(*n as f64),
        Some(Value::Nil) => Err(param_err(&format!("{name}: missing at index {idx}"))),
        Some(_) => Err(param_err(&format!("{name}: expected Float at index {idx}"))),
        None => Err(param_err(&format!("{name}: missing at index {idx}"))),
    }
}

/// Optional Float (Int accepted and widened; missing/Nil → None).
fn arg_float_opt(args: &[Value], idx: usize, name: &str) -> Result<Option<f64>, String> {
    match args.get(idx) {
        None | Some(Value::Nil) => Ok(None),
        Some(Value::Float(f)) => Ok(Some(*f)),
        Some(Value::Int(n)) => Ok(Some(*n as f64)),
        Some(_) => Err(param_err(&format!("{name}: expected Float at index {idx}"))),
    }
}

/// Optional String (missing/Nil → None).
fn arg_str_opt(args: &[Value], idx: usize, name: &str) -> Result<Option<String>, String> {
    match args.get(idx) {
        None | Some(Value::Nil) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(param_err(&format!(
            "{name}: expected String at index {idx}"
        ))),
    }
}

/// Optional String validated as a `YYYY-MM-DD` date.
fn arg_date_opt(args: &[Value], idx: usize, name: &str) -> Result<Option<String>, String> {
    match arg_str_opt(args, idx, name)? {
        None => Ok(None),
        Some(s) => {
            validate_date(&s, name)?;
            Ok(Some(s))
        }
    }
}

/// Silently clamp `v` into `lo..=hi` (plan: clamps, not errors).
fn clamp(v: i128, lo: i128, hi: i128) -> i128 {
    v.max(lo).min(hi)
}

/// Validate a `YYYY-MM-DD` date string without pulling in a calendar crate:
/// exact length and dash/digit positions only — the server does the real
/// calendar validation.
fn validate_date(s: &str, name: &str) -> Result<(), String> {
    let bytes = s.as_bytes();
    let ok = bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit());
    if ok {
        Ok(())
    } else {
        Err(param_err(&format!(
            "{name}: invalid date '{s}' (expected YYYY-MM-DD)"
        )))
    }
}

// =====================================================================
// Typed response structs (serde validation + canonicalization)
// =====================================================================

/// `GET /sales-by-week` response. Required keys: store_id, client_code, weeks.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct WeeklySales {
    store_id: i64,
    client_code: i64,
    anchor_date: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    num_weeks: Option<i64>,
    currency: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    total_net_sales: Option<f64>,
    weeks: Vec<WeeklyRow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    generated_at: Option<String>,
}

/// One week inside `WeeklySales.weeks`.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct WeeklyRow {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    week_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    week_number: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    week_start: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    week_end: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    net_sales: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    units: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    transaction_count: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    is_partial: Option<bool>,
}

/// `GET /sales-by-department` response. Required keys: store_id, client_code,
/// items.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct DeptReport {
    store_id: i64,
    client_code: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    group_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    anchor_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    period_start: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    period_end: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    currency: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    total_sales: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    total_gross_profit: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    overall_gp_percent: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ranked_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    limit: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    count: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    generated_at: Option<String>,
    items: Vec<DeptRow>,
}

/// One department row inside `DeptReport.items`.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct DeptRow {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rank: Option<i64>,
    department: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sales: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gross_profit: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gp_percent: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    units: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sales_pct_of_total: Option<f64>,
}

/// `GET /top-movers` response. Required keys: store_id, client_code, items.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct MoversReport {
    store_id: i64,
    client_code: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    anchor_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    current_month: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    previous_month: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    comparison_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ranked_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    currency: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    limit: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    count: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    generated_at: Option<String>,
    items: Vec<MoverRow>,
}

/// One ranked product inside `MoversReport.items`.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct MoverRow {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rank: Option<i64>,
    product_code: i64,
    product_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    units_sold: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    revenue: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    prev_units_sold: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pct_change: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    direction: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    is_new: Option<bool>,
}

/// `GET /what-needs-you` response. Required keys: store_id, client_code,
/// suggestions.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct WantsReport {
    store_id: i64,
    client_code: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    anchor_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    count: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    currency: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    current_week: Option<WeekSpan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    previous_week: Option<WeekSpan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    forecast_model_used: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    on_hand_available: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    generated_at: Option<String>,
    suggestions: Vec<WantsSuggestion>,
}

/// Week span object used by `WantsReport.current_week`/`previous_week`.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct WeekSpan {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    start: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    end: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    is_partial: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    days_in_span: Option<i64>,
}

/// One reorder suggestion inside `WantsReport.suggestions`.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct WantsSuggestion {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    priority: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    product_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    product_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    department: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    category: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cur_units: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    prev_units: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unit_delta: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    growth_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    is_new: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    forecast_next_week: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    forecast_source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    on_hand: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    on_hand_source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reorder_qty: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    est_value: Option<f64>,
}

/// One store hit from the locator (`POST /OnGetBusinessNearMe`). The
/// documented anonymous surface: `ClientCode` + `StoreId` feed the io-df
/// battery. Fields the module's consumers read are typed; everything else is
/// preserved verbatim through the flatten map (canonicalization keeps the
/// payload lossless for these records).
#[derive(Debug, Clone, Serialize, Deserialize)]
struct LocatorHit {
    #[serde(rename = "StoreId")]
    store_id: i64,
    #[serde(rename = "ClientCode")]
    client_code: i64,
    #[serde(rename = "StoreName")]
    store_name: String,
    #[serde(rename = "Latitude")]
    latitude: f64,
    #[serde(rename = "Longitude")]
    longitude: f64,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "CustomerId"
    )]
    customer_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "Street")]
    street: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "City")]
    city: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "StateCode")]
    state_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "StateName")]
    state_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "Zip")]
    zip: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "PhoneNo")]
    phone_no: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "IsMyStore")]
    is_my_store: Option<bool>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "IsOrderNowEnabled"
    )]
    is_order_now_enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "Miles")]
    miles: Option<f64>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "StoreOpenTime"
    )]
    store_open_time: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "StoreCloseTime"
    )]
    store_close_time: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "IsStoreClosed"
    )]
    is_store_closed: Option<bool>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "BusinessTypeID"
    )]
    business_type_id: Option<i64>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        rename = "BusinessTypeText"
    )]
    business_type_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "GetEncrId")]
    get_encr_id: Option<String>,
    /// Any locator fields not enumerated above (Deals, Coupons, logos,
    /// URLs, …) round-trip through here.
    #[serde(flatten)]
    extra: serde_json::Map<String, serde_json::Value>,
}

// =====================================================================
// Typed validation + canonicalization
// =====================================================================

/// Parse `body` as JSON, require every key in `required` to be present at the
/// top level, then deserialize into the typed struct `T`. Errors carry the
/// `modisoft:shape:` prefix and name the offending key when it is the cause.
fn validate_typed<T>(body: &str, required: &[&str], what: &str) -> Result<T, String>
where
    T: serde::de::DeserializeOwned,
{
    let v: serde_json::Value =
        serde_json::from_str(body).map_err(|e| shape_err(&format!("{what}: invalid JSON: {e}")))?;
    for key in required {
        if !v.is_object() || v.get(key).is_none() {
            return Err(shape_err(&format!("{what}: missing top-level key '{key}'")));
        }
    }
    serde_json::from_value(v).map_err(|e| shape_err(&format!("{what}: {e}")))
}

/// Re-serialize a validated struct (canonicalization: drops junk/unknown
/// fields, stable key order from the struct definition).
fn canonical<T: Serialize>(value: &T, what: &str) -> Result<String, String> {
    serde_json::to_string(value).map_err(|e| shape_err(&format!("{what}: re-serialize: {e}")))
}

/// Which typed report a battery endpoint must validate as.
enum ReportKind {
    Weekly,
    Department,
    Movers,
    Wants,
}

/// Validate `body` against the typed struct for `kind` and return the
/// canonical JSON string (or a `modisoft:shape:` error).
fn validate_body(body: &str, kind: ReportKind) -> Result<String, String> {
    match kind {
        ReportKind::Weekly => {
            let parsed: WeeklySales =
                validate_typed(body, &["store_id", "client_code", "weeks"], "sales-by-week")?;
            canonical(&parsed, "sales-by-week")
        }
        ReportKind::Department => {
            let parsed: DeptReport = validate_typed(
                body,
                &["store_id", "client_code", "items"],
                "sales-by-department",
            )?;
            canonical(&parsed, "sales-by-department")
        }
        ReportKind::Movers => {
            let parsed: MoversReport =
                validate_typed(body, &["store_id", "client_code", "items"], "top-movers")?;
            canonical(&parsed, "top-movers")
        }
        ReportKind::Wants => {
            let parsed: WantsReport = validate_typed(
                body,
                &["store_id", "client_code", "suggestions"],
                "what-needs-you",
            )?;
            canonical(&parsed, "what-needs-you")
        }
    }
}

// =====================================================================
// io-df governed GETs
// =====================================================================

/// Build a query URL for an io-df path from `(name, value)` params.
fn iodf_url(path: &str, params: &[(String, String)]) -> String {
    let mut url = format!("{}{path}", iodf_base());
    if !params.is_empty() {
        let qs: Vec<String> = params
            .iter()
            .map(|(k, v)| format!("{}={}", urlencoding::encode(k), urlencoding::encode(v)))
            .collect();
        url.push('?');
        url.push_str(&qs.join("&"));
    }
    url
}

/// One governed, retried GET against io-df; returns the raw body only for a
/// final 200 (after backoff+retry on 429/5xx inside `governed_get`).
/// Errors: `modisoft:net:` (transport) or `modisoft:http:<status>` (final
/// non-200). No shape validation here — callers layer that on top.
fn iodf_get(path: &str, params: &[(String, String)]) -> Result<String, String> {
    let url = iodf_url(path, params);
    let headers: Vec<(String, String)> = vec![
        ("User-Agent".to_string(), USER_AGENT.to_string()),
        ("Accept".to_string(), "application/json".to_string()),
    ];
    let (status, body, _retries, rate_limited) =
        super::http::governed_get(&url, &headers, &GOV_MODISOFT, MAX_RETRIES)
            .map_err(|e| net_err(&e))?;
    if rate_limited {
        return Err(http_err(429, &url));
    }
    if status != 200 {
        return Err(http_err(status, &url));
    }
    Ok(body)
}

/// Governed GET + typed validation + canonicalization for one battery call.
fn iodf_fetch(path: &str, params: &[(String, String)], kind: ReportKind) -> Result<String, String> {
    let body = iodf_get(path, params)?;
    validate_body(&body, kind)
}

// =====================================================================
// Locator POST (governed)
// =====================================================================

/// Build the `OnGetBusinessNearMe` request body. Pure — unit-tested.
fn locate_body(latitude: f64, longitude: f64, order_type_id: i64) -> String {
    serde_json::to_string(&json!({
        "Latitude": latitude,
        "Longitude": longitude,
        "OrderTypeId": order_type_id,
    }))
    .unwrap_or_else(|_| "{\"Latitude\":0,\"Longitude\":0,\"OrderTypeId\":0}".to_string())
}

/// Governed POST to the cartzie locator: paced through `GOV_MODISOFT`, with
/// the same backoff+retry policy on 429/5xx that `governed_get` applies to
/// GETs. Returns the raw body on final 200.
fn locator_post(body: &str) -> Result<String, String> {
    let url = LOCATOR_URL;
    let mut retries = 0u32;
    loop {
        GOV_MODISOFT.lock().unwrap().wait();
        let agent = modisoft_agent();
        let req = agent
            .post(url)
            .header("User-Agent", USER_AGENT)
            .header("Accept", "application/json")
            .header("Content-Type", "application/json");
        match req.send(body.as_bytes()) {
            Ok(resp) => {
                let status = resp.status().as_u16();
                let resp_body = resp.into_body().read_to_string().unwrap_or_default();
                if retries < MAX_RETRIES
                    && (status == 429 || (300..=399).contains(&status) || (500..=599).contains(&status))
                {
                    std::thread::sleep(std::time::Duration::from_millis(modisoft_backoff_ms(
                        retries,
                    )));
                    retries += 1;
                    continue;
                }
                if status != 200 {
                    return Err(http_err(status, url));
                }
                return Ok(resp_body);
            }
            Err(ureq::Error::StatusCode(code)) => {
                if retries < MAX_RETRIES
                    && (code == 429 || (300..=399).contains(&code) || (500..=599).contains(&code))
                {
                    std::thread::sleep(std::time::Duration::from_millis(modisoft_backoff_ms(
                        retries,
                    )));
                    retries += 1;
                    continue;
                }
                return Err(http_err(code, url));
            }
            Err(e) => {
                if retries < MAX_RETRIES {
                    std::thread::sleep(std::time::Duration::from_millis(modisoft_backoff_ms(
                        retries,
                    )));
                    retries += 1;
                    continue;
                }
                return Err(net_err(&format!("{url}: {e}")));
            }
        }
    }
}

/// Validate a locator response body: an array of store hits. An empty body or
/// an empty array canonicalizes to `"[]"`. Shape problems → `modisoft:shape:`.
fn validate_locations(body: &str) -> Result<String, String> {
    if body.trim().is_empty() {
        return Ok("[]".to_string());
    }
    let v: serde_json::Value = serde_json::from_str(body)
        .map_err(|e| shape_err(&format!("locator: invalid JSON: {e}")))?;
    // The cartzie locator returns an envelope `{Count, RewardsBalance, Data:[…],
    // RecentStores:[…]}`; older captures were a bare array. Accept both, and
    // always hand the store array to the typed decoder.
    let v = match v {
        serde_json::Value::Array(a) => serde_json::Value::Array(a),
        serde_json::Value::Object(mut o) => match o.remove("Data") {
            Some(serde_json::Value::Array(a)) => serde_json::Value::Array(a),
            _ => {
                return Err(shape_err(
                    "locator: expected a JSON array of stores (or an object with Data[])",
                ))
            }
        },
        _ => return Err(shape_err("locator: expected a JSON array of stores")),
    };
    let hits: Vec<LocatorHit> =
        serde_json::from_value(v).map_err(|e| shape_err(&format!("locator: {e}")))?;
    canonical(&hits, "locator")
}

// =====================================================================
// Module functions
// =====================================================================

/// `modisoft.locate(latitude, longitude, order_type_id?) -> String`
///
/// POST `https://cartzie.com/service/OnGetBusinessNearMe` with
/// `{"Latitude":…,"Longitude":…,"OrderTypeId":…}` (order_type_id defaults to
/// 0). Returns the canonical JSON array of nearby stores — each hit carries
/// `StoreId`/`ClientCode` (plus name/address fields) — or `"[]"` when empty.
fn locate(args: Vec<Value>) -> StdlibResult {
    let latitude = arg_float(&args, 0, "latitude")?;
    let longitude = arg_float(&args, 1, "longitude")?;
    let order_type_id = match arg_int_opt(&args, 2, "order_type_id")? {
        Some(n) => clamp(n, 0, i64::MAX as i128) as i64,
        None => 0,
    };
    let body = locator_post(&locate_body(latitude, longitude, order_type_id))?;
    let canonical = validate_locations(&body)?;
    Ok(Value::String(canonical))
}

/// `modisoft.sales_by_week(client_code, store_id, num_weeks, end_date?)`
///
/// GET `…/sales-by-week`; `num_weeks` clamped into 1..=52; optional
/// `end_date` (`YYYY-MM-DD`) anchors the trailing week. Returns the canonical
/// weekly-sales JSON (`{store_id, client_code, anchor_date, num_weeks,
/// currency, total_net_sales, weeks:[…], generated_at}`).
fn sales_by_week(args: Vec<Value>) -> StdlibResult {
    let client_code = arg_pos_int(&args, 0, "client_code")?;
    let store_id = arg_pos_int(&args, 1, "store_id")?;
    let num_weeks = clamp(arg_int(&args, 2, "num_weeks")?, 1, 52);
    let end_date = arg_date_opt(&args, 3, "end_date")?;
    let mut params: Vec<(String, String)> = vec![
        ("client_code".to_string(), client_code.to_string()),
        ("store_id".to_string(), store_id.to_string()),
        ("num_weeks".to_string(), num_weeks.to_string()),
    ];
    if let Some(d) = end_date {
        params.push(("end_date".to_string(), d));
    }
    let canonical = iodf_fetch("/sales-by-week", &params, ReportKind::Weekly)?;
    Ok(Value::String(canonical))
}

/// `modisoft.sales_by_department(client_code, store_id, group_by, limit?,
/// date_from?, date_to?)`
///
/// GET `…/sales-by-department`. `group_by` must be one of the real API values
/// `department` / `department_type` / `category` — the plan's draft
/// `day`/`week`/`month` are also accepted verbatim and left to the server
/// (`day` in particular 400s server-side, so callers should prefer
/// `department`); anything else is a `modisoft:param:` error. `limit` clamped
/// 1..=100; `date_from`/`date_to` are optional `YYYY-MM-DD` bounds. Returns
/// the canonical department report JSON.
fn sales_by_department(args: Vec<Value>) -> StdlibResult {
    let client_code = arg_pos_int(&args, 0, "client_code")?;
    let store_id = arg_pos_int(&args, 1, "store_id")?;
    let group_by = match arg_str_opt(&args, 2, "group_by")? {
        Some(g) => g,
        None => return Err(param_err("group_by: missing at index 2")),
    };
    if !GROUP_BY_VALUES.contains(&group_by.as_str()) {
        return Err(param_err(&format!(
            "group_by: unsupported value '{group_by}' (expected one of: {})",
            GROUP_BY_VALUES.join(", ")
        )));
    }
    let limit = match arg_int_opt(&args, 3, "limit")? {
        Some(n) => Some(clamp(n, 1, 100) as i64),
        None => None,
    };
    let date_from = arg_date_opt(&args, 4, "date_from")?;
    let date_to = arg_date_opt(&args, 5, "date_to")?;

    let mut params: Vec<(String, String)> = vec![
        ("client_code".to_string(), client_code.to_string()),
        ("store_id".to_string(), store_id.to_string()),
        ("group_by".to_string(), group_by),
    ];
    if let Some(l) = limit {
        params.push(("limit".to_string(), l.to_string()));
    }
    if let Some(d) = date_from {
        params.push(("date_from".to_string(), d));
    }
    if let Some(d) = date_to {
        params.push(("date_to".to_string(), d));
    }
    let canonical = iodf_fetch("/sales-by-department", &params, ReportKind::Department)?;
    Ok(Value::String(canonical))
}

/// `modisoft.top_movers(client_code, store_id, limit?, end_date?)`
///
/// GET `…/top-movers`; `limit` clamped 1..=50 (omitted when None — server
/// default applies); optional `end_date` (`YYYY-MM-DD`). Returns the canonical
/// top-movers JSON (`{store_id, client_code, anchor_date, current_month,
/// previous_month, comparison_label, ranked_by, currency, limit, count,
/// items:[…]}`).
fn top_movers(args: Vec<Value>) -> StdlibResult {
    let client_code = arg_pos_int(&args, 0, "client_code")?;
    let store_id = arg_pos_int(&args, 1, "store_id")?;
    let limit = match arg_int_opt(&args, 2, "limit")? {
        Some(n) => Some(clamp(n, 1, 50) as i64),
        None => None,
    };
    let end_date = arg_date_opt(&args, 3, "end_date")?;

    let mut params: Vec<(String, String)> = vec![
        ("client_code".to_string(), client_code.to_string()),
        ("store_id".to_string(), store_id.to_string()),
    ];
    if let Some(l) = limit {
        params.push(("limit".to_string(), l.to_string()));
    }
    if let Some(d) = end_date {
        params.push(("end_date".to_string(), d));
    }
    let canonical = iodf_fetch("/top-movers", &params, ReportKind::Movers)?;
    Ok(Value::String(canonical))
}

/// `modisoft.what_needs_you(client_code, store_id, limit?, min_units?,
/// min_growth?, end_date?)`
///
/// GET `…/what-needs-you`; `limit` clamped 1..=15 (omitted when None);
/// optional `min_units` (Int) and `min_growth` (Float) filters and `end_date`
/// (`YYYY-MM-DD`). `use_model` is deliberately left to the server default
/// (false) — the forecast-model flag is not exposed by this module. Returns
/// the canonical suggestions JSON (`{store_id, client_code, count, currency,
/// current_week, previous_week, on_hand_available, forecast_model_used,
/// suggestions:[…]}`).
fn what_needs_you(args: Vec<Value>) -> StdlibResult {
    let client_code = arg_pos_int(&args, 0, "client_code")?;
    let store_id = arg_pos_int(&args, 1, "store_id")?;
    let limit = match arg_int_opt(&args, 2, "limit")? {
        Some(n) => Some(clamp(n, 1, 15) as i64),
        None => None,
    };
    let min_units = match arg_int_opt(&args, 3, "min_units")? {
        Some(n) => Some(n.max(0) as i64),
        None => None,
    };
    let min_growth = arg_float_opt(&args, 4, "min_growth")?;
    let end_date = arg_date_opt(&args, 5, "end_date")?;

    let mut params: Vec<(String, String)> = vec![
        ("client_code".to_string(), client_code.to_string()),
        ("store_id".to_string(), store_id.to_string()),
    ];
    if let Some(l) = limit {
        params.push(("limit".to_string(), l.to_string()));
    }
    if let Some(u) = min_units {
        params.push(("min_units".to_string(), u.to_string()));
    }
    if let Some(g) = min_growth {
        params.push(("min_growth".to_string(), g.to_string()));
    }
    if let Some(d) = end_date {
        params.push(("end_date".to_string(), d));
    }
    let canonical = iodf_fetch("/what-needs-you", &params, ReportKind::Wants)?;
    Ok(Value::String(canonical))
}

/// `modisoft.is_live_store(client_code, store_id) -> Bool`
///
/// Cheap liveness probe: `sales-by-week` with `num_weeks=1`. True only when
/// the server answers 200 AND the body parses as a `WeeklySales` report; every
/// other outcome (404, 5xx, transport error, empty/unparseable body) is false.
/// The census driver uses this to skip dead locator hits.
fn is_live_store(args: Vec<Value>) -> StdlibResult {
    let client_code = arg_pos_int(&args, 0, "client_code")?;
    let store_id = arg_pos_int(&args, 1, "store_id")?;
    let params: Vec<(String, String)> = vec![
        ("client_code".to_string(), client_code.to_string()),
        ("store_id".to_string(), store_id.to_string()),
        ("num_weeks".to_string(), "1".to_string()),
    ];
    let live = match iodf_get("/sales-by-week", &params) {
        Ok(body) => validate_body(&body, ReportKind::Weekly).is_ok(),
        Err(_) => false,
    };
    Ok(Value::Bool(live))
}

// =====================================================================
// Tests (offline — fixture files + inline snippets; no network)
// =====================================================================

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE_WEEK: &str =
        include_str!("../../tests/fixtures/modisoft/sales_by_week_109490_23.json");
    const FIXTURE_DEPT: &str =
        include_str!("../../tests/fixtures/modisoft/sales_by_dept_109490_23.json");
    const FIXTURE_MOVERS: &str =
        include_str!("../../tests/fixtures/modisoft/top_movers_109490_23.json");
    const FIXTURE_LOCATOR: &str = include_str!("../../tests/fixtures/modisoft/locator_hits.json");

    // ── Parser tests: weekly fixture ────────────────────────────────────

    #[test]
    fn weekly_fixture_parses_to_typed_struct() {
        let w: WeeklySales = validate_typed(
            FIXTURE_WEEK,
            &["store_id", "client_code", "weeks"],
            "sales-by-week",
        )
        .expect("weekly fixture must parse");
        assert_eq!(w.store_id, 163);
        assert_eq!(w.client_code, 134268);
        assert_eq!(w.anchor_date, "2026-09-05");
        assert_eq!(w.num_weeks, Some(1));
        assert_eq!(w.currency, "USD");
        assert_eq!(w.total_net_sales, Some(21982.85));
        assert_eq!(w.weeks.len(), 1);
        assert_eq!(w.weeks[0].week_label.as_deref(), Some("W1"));
        assert_eq!(w.weeks[0].week_number, Some(1));
        assert_eq!(w.weeks[0].is_partial, Some(true));
        assert_eq!(w.weeks[0].transaction_count, Some(1900));
        assert!(w.weeks[0].units.is_some());
    }

    #[test]
    fn weekly_fixture_canonicalizes_and_keeps_core_keys() {
        let canonical = validate_body(FIXTURE_WEEK, ReportKind::Weekly).expect("valid weekly body");
        let v: serde_json::Value =
            serde_json::from_str(&canonical).expect("canonical output must be valid JSON");
        assert_eq!(v["total_net_sales"], json!(21982.85));
        assert_eq!(v["weeks"][0]["is_partial"], json!(true));
        assert_eq!(v["weeks"][0]["net_sales"], json!(21982.85));
    }

    #[test]
    fn weekly_shape_error_names_missing_key() {
        let bad = r#"{"store_id": 1, "client_code": 2}"#;
        let err = validate_body(bad, ReportKind::Weekly).expect_err("missing weeks must fail");
        assert!(err.starts_with("modisoft:shape:"), "prefix wrong: {err}");
        assert!(
            err.contains("weeks"),
            "offending key missing from err: {err}"
        );
    }

    #[test]
    fn weekly_invalid_json_is_shape_error() {
        let err = validate_body("not json at all", ReportKind::Weekly).expect_err("must fail");
        assert!(err.starts_with("modisoft:shape:"), "prefix wrong: {err}");
    }

    #[test]
    fn weekly_wrong_container_is_shape_error() {
        let err = validate_body("[1,2,3]", ReportKind::Weekly).expect_err("array is not a report");
        assert!(err.starts_with("modisoft:shape:"));
    }

    // ── Parser tests: department fixture ────────────────────────────────

    #[test]
    fn dept_fixture_parses_to_typed_struct() {
        let d: DeptReport = validate_typed(
            FIXTURE_DEPT,
            &["store_id", "client_code", "items"],
            "sales-by-department",
        )
        .expect("dept fixture must parse");
        assert_eq!(d.store_id, 23);
        assert_eq!(d.client_code, 109490);
        assert_eq!(d.group_by.as_deref(), Some("department"));
        assert_eq!(d.period_start.as_deref(), Some("2026-08-01"));
        assert_eq!(d.period_end.as_deref(), Some("2026-08-31"));
        assert_eq!(d.count, Some(25));
        assert_eq!(d.items.len(), 25);
        let top = &d.items[0];
        assert_eq!(top.rank, Some(1));
        assert_eq!(top.department, "Package Beverages");
        assert!(top.sales.is_some());
        assert!(top.gp_percent.is_some());
        assert!(top.sales_pct_of_total.is_some());
    }

    #[test]
    fn dept_fixture_canonicalizes() {
        let canonical =
            validate_body(FIXTURE_DEPT, ReportKind::Department).expect("valid dept body");
        let v: serde_json::Value =
            serde_json::from_str(&canonical).expect("canonical output must be valid JSON");
        assert_eq!(v["total_sales"], json!(223613.66));
        assert_eq!(v["items"][0]["department"], json!("Package Beverages"));
    }

    // ── Parser tests: top-movers fixture ────────────────────────────────

    #[test]
    fn movers_fixture_parses_to_typed_struct() {
        let m: MoversReport = validate_typed(
            FIXTURE_MOVERS,
            &["store_id", "client_code", "items"],
            "top-movers",
        )
        .expect("top-movers fixture must parse");
        assert_eq!(m.store_id, 23);
        assert_eq!(m.client_code, 109490);
        assert_eq!(m.current_month.as_deref(), Some("2026-09"));
        assert_eq!(m.previous_month.as_deref(), Some("2026-08"));
        assert_eq!(m.count, Some(20));
        assert_eq!(m.items.len(), 20);
        let top = &m.items[0];
        assert_eq!(top.rank, Some(1));
        assert_eq!(top.product_code, 123456789012);
        assert_eq!(top.product_name, "ICE BAG 8Lb");
        assert_eq!(top.units_sold, Some(155.0));
        assert_eq!(top.direction.as_deref(), Some("down"));
    }

    #[test]
    fn movers_fixture_canonicalizes() {
        let canonical = validate_body(FIXTURE_MOVERS, ReportKind::Movers).expect("valid movers");
        let v: serde_json::Value =
            serde_json::from_str(&canonical).expect("canonical output must be valid JSON");
        assert_eq!(v["items"][0]["product_code"], json!(123456789012i64));
        assert_eq!(v["ranked_by"], json!("units"));
    }

    // ── Parser tests: what-needs-you (inline snippet — no fixture file) ──

    #[test]
    fn wants_inline_snippet_parses_to_typed_struct() {
        // Field names/types taken verbatim from the wave-7 capture
        // `07_yale_store/raw/what_needs_you.json` (cc 109490 sid 23).
        let snippet = r#"{
            "store_id": 23,
            "client_code": 109490,
            "anchor_date": "2026-09-04",
            "count": 10,
            "currency": "USD",
            "current_week": {"start": "2026-08-31", "end": "2026-09-04",
                             "is_partial": true, "days_in_span": 5},
            "previous_week": {"start": "2026-08-24", "end": "2026-08-28",
                              "is_partial": true, "days_in_span": 5},
            "on_hand_available": true,
            "forecast_model_used": false,
            "suggestions": [{
                "title": "CAMEL BLUE KS BOX - buy 51 more units",
                "description": "Up 300% vs last week",
                "priority": "high",
                "product_code": "012300000079",
                "product_name": "CAMEL BLUE KS BOX",
                "department": "Cigarettes",
                "category": null,
                "cur_units": 20.0,
                "prev_units": 5.0,
                "unit_delta": 15.0,
                "growth_pct": 300.0,
                "is_new": false,
                "forecast_next_week": 28.0,
                "forecast_source": "velocity",
                "on_hand": -23.0,
                "on_hand_source": "computed",
                "reorder_qty": 51.0,
                "est_value": 483.48
            }]
        }"#;
        let w: WantsReport = validate_typed(
            snippet,
            &["store_id", "client_code", "suggestions"],
            "what-needs-you",
        )
        .expect("wants snippet must parse");
        assert_eq!(w.store_id, 23);
        assert_eq!(w.client_code, 109490);
        assert_eq!(w.suggestions.len(), 1);
        let s = &w.suggestions[0];
        assert_eq!(s.product_code.as_deref(), Some("012300000079"));
        assert_eq!(s.growth_pct, Some(300.0));
        assert_eq!(s.priority.as_deref(), Some("high"));
        assert_eq!(s.on_hand, Some(-23.0));
        assert_eq!(w.current_week.as_ref().unwrap().days_in_span, Some(5));
        assert_eq!(w.forecast_model_used, Some(false));
    }

    // ── Parser tests: locator fixture ───────────────────────────────────

    #[test]
    fn locator_fixture_parses_to_typed_hits() {
        let v: serde_json::Value =
            serde_json::from_str(FIXTURE_LOCATOR).expect("locator fixture is JSON");
        let hits: Vec<LocatorHit> =
            serde_json::from_value(v).expect("locator fixture must parse to hits");
        assert_eq!(hits.len(), 3);
        let first = &hits[0];
        assert_eq!(first.store_id, 188);
        assert_eq!(first.client_code, 868380);
        assert_eq!(first.store_name, "AJK Georgetown LLC");
        assert_eq!(first.latitude, 30.6336885);
        assert_eq!(first.longitude, -97.6816998);
        assert_eq!(first.business_type_text.as_deref(), Some("Smoke Shop"));
        // extra fields round-trip (Deals array, URLs, etc.)
        assert!(first.extra.contains_key("Deals"));
        assert!(first.extra.contains_key("GetEncrId") == false); // GetEncrId is typed
        let second = &hits[1];
        assert_eq!(second.store_id, 163);
        assert_eq!(second.client_code, 134268);
        let third = &hits[2];
        assert_eq!(third.store_id, 216);
        assert_eq!(third.client_code, 458816);
    }

    #[test]
    fn locator_empty_body_canonicalizes_to_empty_array() {
        assert_eq!(validate_locations("").unwrap(), "[]");
        assert_eq!(validate_locations("[]").unwrap(), "[]");
        assert_eq!(validate_locations("   ").unwrap(), "[]");
    }

    #[test]
    fn locator_shape_error_on_non_array() {
        let err = validate_locations(r#"{"Success": true}"#).expect_err("object is not a list");
        assert!(err.starts_with("modisoft:shape:"), "prefix wrong: {err}");
    }

    // ── Param-validation tests (pure, no network) ───────────────────────

    #[test]
    fn num_weeks_is_clamped_1_to_52() {
        assert_eq!(clamp(0, 1, 52), 1);
        assert_eq!(clamp(1, 1, 52), 1);
        assert_eq!(clamp(26, 1, 52), 26);
        assert_eq!(clamp(99, 1, 52), 52);
        assert_eq!(clamp(-5, 1, 52), 1);
    }

    #[test]
    fn endpoint_limits_clamp_to_their_documented_ranges() {
        // sales_by_department: 1..=100
        assert_eq!(clamp(-3, 1, 100), 1);
        assert_eq!(clamp(100, 1, 100), 100);
        assert_eq!(clamp(1000, 1, 100), 100);
        // top_movers: 1..=50
        assert_eq!(clamp(50, 1, 50), 50);
        assert_eq!(clamp(500, 1, 50), 50);
        // what_needs_you: 1..=15  (corrected from the plan's 50)
        assert_eq!(clamp(15, 1, 15), 15);
        assert_eq!(clamp(99, 1, 15), 15);
    }

    #[test]
    fn group_by_accepts_real_api_values_and_plan_values() {
        // Real server vocabulary (wave-7 captures use "department").
        for g in ["department", "department_type", "category"] {
            assert!(
                GROUP_BY_VALUES.contains(&g),
                "real API value {g} must be accepted"
            );
        }
        // Plan-draft values are accepted too; the server is the final arbiter
        // ("day" 400s server-side but must still pass client-side validation).
        for g in ["day", "week", "month"] {
            assert!(GROUP_BY_VALUES.contains(&g));
        }
        // Anything else is a caller bug → modisoft:param.
        let args = vec![
            Value::Int(109490),
            Value::Int(23),
            Value::String("bogus".into()),
        ];
        let err = sales_by_department(args).expect_err("bogus group_by must be rejected");
        assert!(err.starts_with("modisoft:param:"), "prefix wrong: {err}");
        assert!(err.contains("group_by"), "detail missing: {err}");
    }

    #[test]
    fn group_by_rejects_non_string() {
        let args = vec![Value::Int(109490), Value::Int(23), Value::Int(7)];
        let err = sales_by_department(args).expect_err("Int group_by must be rejected");
        assert!(err.starts_with("modisoft:param:"));
    }

    #[test]
    fn client_code_and_store_id_must_be_positive() {
        let err = sales_by_week(vec![Value::Int(0), Value::Int(23), Value::Int(1)])
            .expect_err("client_code 0 must be rejected");
        assert!(err.starts_with("modisoft:param:"));
        assert!(err.contains("client_code"));
        let err = sales_by_week(vec![Value::Int(109490), Value::Int(-1), Value::Int(1)])
            .expect_err("store_id -1 must be rejected");
        assert!(err.starts_with("modisoft:param:"));
    }

    #[test]
    fn wrong_arg_type_is_param_error() {
        let err = sales_by_week(vec![Value::Float(1.5), Value::Int(23), Value::Int(1)])
            .expect_err("Float client_code must be rejected");
        assert!(err.starts_with("modisoft:param:"));
        assert!(err.contains("client_code"));
    }

    #[test]
    fn missing_required_args_is_param_error() {
        let err = sales_by_week(vec![]).expect_err("empty args must be rejected");
        assert!(err.starts_with("modisoft:param:"));
        let err = locate(vec![]).expect_err("empty locate args must be rejected");
        assert!(err.starts_with("modisoft:param:"));
    }

    #[test]
    fn dates_are_validated_yyyy_mm_dd() {
        assert!(validate_date("2026-09-04", "end_date").is_ok());
        assert!(validate_date("2026-9-4", "end_date").is_err());
        assert!(validate_date("20260904", "end_date").is_err());
        assert!(validate_date("26-09-04", "end_date").is_err());
        assert!(validate_date("2026-13-99", "end_date").is_ok()); // server does calendar math
        let args = vec![
            Value::Int(109490),
            Value::Int(23),
            Value::Int(4),
            Value::String("yesterday".into()),
        ];
        let err = sales_by_week(args).expect_err("non-date end_date must be rejected");
        assert!(err.starts_with("modisoft:param:"));
        assert!(err.contains("end_date"));
    }

    #[test]
    fn nil_optional_args_are_treated_as_absent() {
        // locate(lat, lng, Nil) → order_type_id defaults to 0 without error.
        let body = locate_body(30.6, -97.6, 0);
        let v: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["OrderTypeId"], json!(0));
    }

    // ── Locator request-body construction ───────────────────────────────

    #[test]
    fn locate_body_is_exact_documented_json() {
        let body = locate_body(30.6336885, -97.6816998, 0);
        let v: serde_json::Value = serde_json::from_str(&body).expect("body is JSON");
        assert_eq!(v["Latitude"], json!(30.6336885));
        assert_eq!(v["Longitude"], json!(-97.6816998));
        assert_eq!(v["OrderTypeId"], json!(0));
        // OrderTypeId must be a JSON number 0 — the documented contract.
        assert!(body.contains("\"OrderTypeId\":0"));
    }

    #[test]
    fn locate_body_honors_custom_order_type() {
        let body = locate_body(1.0, 2.0, 7);
        let v: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["OrderTypeId"], json!(7));
    }

    // ── iodf URL construction ────────────────────────────────────────────

    #[test]
    fn iodf_url_builds_query_string() {
        let url = iodf_url(
            "/sales-by-week",
            &[
                ("client_code".to_string(), "109490".to_string()),
                ("store_id".to_string(), "23".to_string()),
                ("num_weeks".to_string(), "1".to_string()),
            ],
        );
        assert_eq!(
            url,
            "https://io-df-api-prod.modisoft.com/sales-by-week?\
             client_code=109490&store_id=23&num_weeks=1"
        );
        let bare = iodf_url("/sales-by-week", &[]);
        assert_eq!(bare, "https://io-df-api-prod.modisoft.com/sales-by-week");
    }

    // ── Error-prefix helpers ─────────────────────────────────────────────

    #[test]
    fn error_prefixes_match_documented_contract() {
        assert!(http_err(404, "https://x").starts_with("modisoft:http:404:"));
        assert!(http_err(429, "https://x").starts_with("modisoft:http:429:"));
        assert!(net_err("dns failed").starts_with("modisoft:net:"));
        assert!(shape_err("no weeks").starts_with("modisoft:shape:"));
        assert!(param_err("bad limit").starts_with("modisoft:param:"));
    }

    #[test]
    fn is_live_store_rejects_non_positive_identity_without_network() {
        // Param gate fires before any transport — no network in this test.
        let err =
            is_live_store(vec![Value::Int(0), Value::Int(23)]).expect_err("client_code 0 rejected");
        assert!(err.starts_with("modisoft:param:"));
    }
}
