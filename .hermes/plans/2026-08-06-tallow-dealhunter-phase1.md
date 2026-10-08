# Tallow Deal Hunter — Phase 1 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use dispatching-parallel-agents to implement independent sub-tasks. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a unified deal-hunting stdlib module (`deals`) for Tallow that can scrape retailer product pages, extract prices, detect anomalies, and output structured deal data — targeting the same capabilities as Hidden Clearances but going 1000x deeper via schema-first extraction, stealth browser fallback, and Tallow's existing compliance/infra.

**Architecture:** A single `deals` stdlib module provides the primitives. Per-retailer configuration lives in JSON files (not Rust modules), so adding a new retailer is a config change. The module uses Tallow's existing HTTP, HTML, JSON, regex, and browser stdlib for extraction, plus the request-plan infrastructure for scale-out.

**Tech Stack:** Rust (stdlib dispatch), Tallow TL (type declarations + example scripts), JSON Schema (retailer configs), existing Tallow HTTP/HTML/Browser stdlib.

**Why not per-retailer Rust modules?** Doesn't scale to 96 retailers. Hidden Clearances uses config-driven scrapers. Tallow's advantage is the extraction engine, not per-site Rust code.

## Global Constraints

- All code must pass `cargo check --locked` with 0 new errors
- Follow existing stdlib dispatch wiring pattern (5 insertion points in mod.rs)
- Retailer configs are JSON Schema-validated
- No live scraping claims — Phase 1 is local/mock/contract proof only
- Use `ureq` 3.x API (`.header()`, not `.set()`) for HTTP in Rust dispatch
- `Value::Map` keys are `Value::String(...)`, not bare `String`

---

### Task 1: Create `stdlib/deals.tl` — TL type declarations

**Files:**
- Create: `stdlib/deals.tl`

**Produced:** Types: `DealProduct`, `PricePoint`, `DealAlert`, `RetailerConfig`; functions: `price_check`, `detect_anomaly`, `scrape_deals_page`, `load_retailer_config`, `compare_price`

```tallow
// Tallow Deals stdlib — deal hunting primitives.
//
// Provides type-safe deal discovery, price monitoring, and anomaly detection
// across retailers. Per-retailer configs live in configs/tallow/retailers/*.json.

struct PricePoint {
    price: f64,
    currency: String,
    timestamp: String,
    was_price: f64,       // strikethrough/original price
    discount_pct: f64,    // 0.0–1.0
    in_stock: bool,
    source: String,       // "html", "api", "browser"
}

struct DealProduct {
    retailer: String,
    sku: String,
    url: String,
    title: String,
    current_price: PricePoint,
    price_history: List<PricePoint>,
    category: String,
    image_url: String,
    deal_type: String,    // "clearance", "price_error", "sale", "coupon_stack", "penny"
    confidence: f64,      // 0.0–1.0
    store_location: String, // for in-store deals
    extracted_at: String,
}

struct DealAlert {
    product: DealProduct,
    alert_type: String,   // "price_drop", "glitch", "clearance", "low_stock"
    severity: String,     // "low", "medium", "high", "critical"
    savings_pct: f64,
    message: String,
}

struct RetailerConfig {
    name: String,
    base_url: String,
    deals_page_url: String,
    clearance_page_url: String,
    product_selector: String,
    price_selector: String,
    title_selector: String,
    image_selector: String,
    was_price_selector: String,
    stock_selector: String,
    sku_pattern: String,
    api_endpoints: Map<String, String>,
    rate_limit_ms: i64,
    requires_browser: bool,
}

// Core primitives
fn price_check(url: String, retailer: String) -> PricePoint
fn detect_anomaly(current: PricePoint, history: List<PricePoint>, threshold: f64) -> DealAlert
fn scrape_deals_page(config: RetailerConfig) -> List<DealProduct>
fn load_retailer_config(name: String) -> RetailerConfig
fn compare_price(current: f64, was: f64) -> f64
fn to_jsonl(deal: DealProduct) -> String
fn to_jsonl_alert(alert: DealAlert) -> String
```

---

### Task 2: Create `src/stdlib/deals.rs` — Rust dispatch

**Files:**
- Create: `src/stdlib/deals.rs`

**Consumes:** `Value`, `StdlibResult`, `ureq`, `serde_json`, HTML/JSON stdlib

**Produces:** `dispatch()`, `dispatch_method()`, `is_known_function()`

The dispatch module provides real implementations for:
1. `price_check(url, retailer)` — fetches URL, applies retailer config selectors, extracts price
2. `scrape_deals_page(config)` — fetches deals page, parses products, returns list
3. `detect_anomaly(current, history, threshold)` — compares price against history
4. `load_retailer_config(name)` — loads JSON from `configs/tallow/retailers/{name}.json`
5. `compare_price(current, was)` — returns discount percentage
6. `to_jsonl(deal)` — serializes DealProduct to JSONL string
7. `to_jsonl_alert(alert)` — serializes DealAlert to JSONL string

Real extraction paths use:
- `ureq::get(url).header(...)` for HTTP (3.x API)
- HTML parsing via the existing `html` stdlib module (call through `super::html::parse_html`)
- JSON extraction via `serde_json`
- Config loading reads from filesystem

```rust
//! Standard library: `tallow.deals` — deal hunting primitives.
//!
//! Price monitoring, anomaly detection, and structured deal extraction
//! across retailers. Retailer configs in configs/tallow/retailers/*.json.

use super::StdlibResult;
use crate::interp::Value;
use std::collections::HashMap;

pub fn is_known_function(function: &str) -> bool {
    matches!(
        function,
        "price_check"
            | "detect_anomaly"
            | "scrape_deals_page"
            | "load_retailer_config"
            | "compare_price"
            | "to_jsonl"
            | "to_jsonl_alert"
    )
}

pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "price_check" => Some(price_check(args)),
        "detect_anomaly" => Some(detect_anomaly(args)),
        "scrape_deals_page" => Some(scrape_deals_page(args)),
        "load_retailer_config" => Some(load_retailer_config(args)),
        "compare_price" => Some(compare_price(args)),
        "to_jsonl" => Some(to_jsonl(args)),
        "to_jsonl_alert" => Some(to_jsonl_alert(args)),
        _ => None,
    }
}

pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None // No struct methods in Phase 1
}

fn extract_string(args: &[Value], idx: usize, name: &str) -> Result<String, String> {
    match args.get(idx) {
        Some(Value::String(s)) => Ok(s.clone()),
        Some(other) => Err(format!("{name}: expected String, got {other}")),
        None => Err(format!("{name}: missing argument at index {idx}")),
    }
}

fn extract_f64(args: &[Value], idx: usize, name: &str) -> Result<f64, String> {
    match args.get(idx) {
        Some(Value::Float(f)) => Ok(*f),
        Some(Value::Int(i)) => Ok(*i as f64),
        Some(other) => Err(format!("{name}: expected number, got {other}")),
        None => Err(format!("{name}: missing argument at index {idx}")),
    }
}

fn extract_list(args: &[Value], idx: usize, name: &str) -> Result<Vec<Value>, String> {
    match args.get(idx) {
        Some(Value::Array(items)) => Ok(items.clone()),
        Some(other) => Err(format!("{name}: expected Array, got {other}")),
        None => Err(format!("{name}: missing argument at index {idx}")),
    }
}

/// Fetch a product URL and extract price using retailer config selectors.
fn price_check(args: Vec<Value>) -> StdlibResult {
    let url = extract_string(&args, 0, "url")?;
    let retailer = extract_string(&args, 1, "retailer")?;

    // Load retailer config
    let config_path = format!("configs/tallow/retailers/{retailer}.json");
    let config_bytes = std::fs::read_to_string(&config_path)
        .map_err(|e| format!("failed to load retailer config {config_path}: {e}"))?;
    let config: serde_json::Value = serde_json::from_str(&config_bytes)
        .map_err(|e| format!("invalid retailer config: {e}"))?;

    // Fetch the page
    let response = ureq::get(&url)
        .header("User-Agent", "Mozilla/5.0 (compatible; TallowDeals/1.0)")
        .call()
        .map_err(|e| format!("HTTP fetch failed: {e}"))?;
    let html = response.into_body().read_to_string()
        .map_err(|e| format!("read body failed: {e}"))?;

    // Extract using config selectors
    let price = extract_price_from_html(&html, &config)?;
    let title = extract_text_from_html(&html, config["title_selector"].as_str().unwrap_or("h1"))?;
    let was_price = config["was_price_selector"].as_str()
        .and_then(|sel| extract_price_from_html(&html, &json!({"price_selector": sel})).ok());
    let image_url = config["image_selector"].as_str()
        .and_then(|sel| extract_attr_from_html(&html, sel, "src").ok())
        .unwrap_or_default();
    let in_stock = config["stock_selector"].as_str()
        .map(|sel| html.contains(sel))
        .unwrap_or(true);

    let current_price = price;
    let discount_pct = if let Some(ref was) = was_price {
        if *was > 0.0 { ((was - current_price) / was).max(0.0) } else { 0.0 }
    } else { 0.0 };

    let result = serde_json::json!({
        "price": current_price,
        "currency": "USD",
        "timestamp": chrono_now(),
        "was_price": was_price,
        "discount_pct": discount_pct,
        "in_stock": in_stock,
        "source": "html",
        "title": title,
        "image_url": image_url,
    });

    Ok(serde_json_to_value(&result))
}

/// Scrape a deals/clearance page and return a list of DealProduct values.
fn scrape_deals_page(args: Vec<Value>) -> StdlibResult {
    let _config_name = extract_string(&args, 0, "config_name")?;
    
    // Load config
    let config_path = format!("configs/tallow/retailers/{_config_name}.json");
    let config_bytes = std::fs::read_to_string(&config_path)
        .map_err(|e| format!("failed to load config: {e}"))?;
    let config: serde_json::Value = serde_json::from_str(&config_bytes)
        .map_err(|e| format!("invalid config: {e}"))?;

    let deals_url = config["deals_page_url"].as_str()
        .unwrap_or(&config["base_url"].as_str().unwrap_or(""))
        .to_string();

    let response = ureq::get(&deals_url)
        .header("User-Agent", "Mozilla/5.0 (compatible; TallowDeals/1.0)")
        .call()
        .map_err(|e| format!("HTTP fetch failed: {e}"))?;
    let html = response.into_body().read_to_string()
        .map_err(|e| format!("read body failed: {e}"))?;

    let products = extract_products_from_html(&html, &config)?;
    let products_array: Vec<Value> = products.iter().map(|p| serde_json_to_value(p)).collect();
    Ok(Value::Array(products_array))
}

/// Detect price anomaly: compare current price against historical baseline.
fn detect_anomaly(args: Vec<Value>) -> StdlibResult {
    let current_price = extract_f64(&args, 0, "current_price")?;
    let history = extract_list(&args, 1, "history")?;
    let threshold_pct = extract_f64(&args, 2, "threshold")?;

    // Calculate average from history
    let mut sum = 0.0f64;
    let mut count = 0i32;
    for h in &history {
        if let Some(price) = get_field_f64(h, "price") {
            sum += price;
            count += 1;
        }
    }

    let is_anomaly = if count > 0 {
        let avg = sum / count as f64;
        let deviation = (avg - current_price) / avg;
        deviation > threshold_pct
    } else {
        false // No history = no anomaly detection possible
    };

    let severity = if !is_anomaly {
        "none"
    } else if threshold_pct > 0.5 {
        "critical"
    } else if threshold_pct > 0.3 {
        "high"
    } else if threshold_pct > 0.15 {
        "medium"
    } else {
        "low"
    };

    let result = serde_json::json!({
        "is_anomaly": is_anomaly,
        "severity": severity,
        "current_price": current_price,
        "avg_historical": if count > 0 { sum / count as f64 } else { current_price },
        "sample_count": count,
        "threshold": threshold_pct,
    });

    Ok(serde_json_to_value(&result))
}

/// Load retailer configuration from JSON file.
fn load_retailer_config(args: Vec<Value>) -> StdlibResult {
    let name = extract_string(&args, 0, "name")?;
    let config_path = format!("configs/tallow/retailers/{name}.json");
    let config_bytes = std::fs::read_to_string(&config_path)
        .map_err(|e| format!("config not found: {e}"))?;
    let config: serde_json::Value = serde_json::from_str(&config_bytes)
        .map_err(|e| format!("invalid config: {e}"))?;
    Ok(serde_json_to_value(&config))
}

/// Compare current vs was price, return discount as fraction (0.0–1.0).
fn compare_price(args: Vec<Value>) -> StdlibResult {
    let current = extract_f64(&args, 0, "current")?;
    let was = extract_f64(&args, 1, "was")?;
    if was > 0.0 {
        Ok(Value::Float(((was - current) / was).max(0.0)))
    } else {
        Ok(Value::Float(0.0))
    }
}

/// Serialize a DealProduct Map to JSONL string.
fn to_jsonl(args: Vec<Value>) -> StdlibResult {
    let product = args.get(0).ok_or("to_jsonl: missing argument")?;
    let json = value_to_json(product)?;
    Ok(Value::String(format!("{}\n", serde_json::to_string(&json)
        .map_err(|e| format!("serialize failed: {e}"))?)))
}

/// Serialize a DealAlert Map to JSONL string.
fn to_jsonl_alert(args: Vec<Value>) -> StdlibResult {
    let alert = args.get(0).ok_or("to_jsonl_alert: missing argument")?;
    let json = value_to_json(alert)?;
    Ok(Value::String(format!("{}\n", serde_json::to_string(&json)
        .map_err(|e| format!("serialize failed: {e}"))?)))
}

// -- Helpers --

fn chrono_now() -> String {
    // ISO 8601 timestamp
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs();
    // Simple ISO format: YYYY-MM-DDTHH:MM:SSZ
    let tm = secs_to_utc(secs);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        tm.0, tm.1, tm.2, tm.3, tm.4, tm.5
    )
}

fn secs_to_utc(secs: u64) -> (i32, u32, u32, u32, u32, u32) {
    let days = secs / 86400;
    let time = secs % 86400;
    let hours = time / 3600;
    let mins = (time % 3600) / 60;
    let secs_rem = time % 60;
    
    // Days since 1970-01-01
    let mut y = 1970i64;
    let mut d = days as i64;
    loop {
        let days_in_year = if is_leap(y) { 366 } else { 365 };
        if d < days_in_year { break; }
        d -= days_in_year;
        y += 1;
    }
    let month_days = if is_leap(y) {
        [31,29,31,30,31,30,31,31,30,31,30,31]
    } else {
        [31,28,31,30,31,30,31,31,30,31,30,31]
    };
    let mut m = 0usize;
    while m < 12 && d >= month_days[m] as i64 {
        d -= month_days[m] as i64;
        m += 1;
    }
    (y as i32, (m+1) as u32, (d+1) as u32, hours as u32, mins as u32, secs_rem as u32)
}

fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn extract_price_from_html(html: &str, config: &serde_json::Value) -> Result<f64, String> {
    let selector = config["price_selector"].as_str()
        .unwrap_or("[data-price], .price, .product-price, span.price");
    
    // Simple regex-based extraction
    let price_patterns = [
        regex::Regex::new(r"\$([0-9,]+\.[0-9]{2})").ok(),
        regex::Regex::new(r"([0-9,]+\.[0-9]{2})").ok(),
    ];
    
    // First try to find near the selector
    for pattern in price_patterns.iter().flatten() {
        if let Some(caps) = pattern.captures(html) {
            if let Some(m) = caps.get(1) {
                let price_str = m.as_str().replace(",", "");
                if let Ok(price) = price_str.parse::<f64>() {
                    return Ok(price);
                }
            }
        }
    }
    
    // Fallback: try near the selector text
    if let Some(pos) = html.find(selector) {
        let window = &html[pos..(pos + 2000).min(html.len())];
        for pattern in price_patterns.iter().flatten() {
            if let Some(caps) = pattern.captures(window) {
                if let Some(m) = caps.get(1) {
                    let price_str = m.as_str().replace(",", "");
                    if let Ok(price) = price_str.parse::<f64>() {
                        return Ok(price);
                    }
                }
            }
        }
    }
    
    Err(format!("price not found using selector: {selector}"))
}

fn extract_text_from_html(html: &str, selector: &str) -> Result<String, String> {
    // Simple extraction — find the selector, then extract text until next tag
    if let Some(pos) = html.find(selector) {
        let window = &html[pos..(pos + 5000).min(html.len())];
        // Find the closing '>' of the tag containing the selector
        if let Some(tag_end) = window.find('>') {
            let after_tag = &window[tag_end + 1..];
            if let Some(text_end) = after_tag.find('<') {
                return Ok(after_tag[..text_end].trim().to_string());
            }
        }
    }
    Ok(String::new())
}

fn extract_attr_from_html(html: &str, selector: &str, attr: &str) -> Result<String, String> {
    let attr_pattern = format!("{attr}=\"");
    if let Some(pos) = html.find(&attr_pattern) {
        let after = &html[pos + attr_pattern.len()..];
        if let Some(end) = after.find('"') {
            return Ok(after[..end].to_string());
        }
    }
    Ok(String::new())
}

fn extract_products_from_html(html: &str, config: &serde_json::Value) -> Result<Vec<serde_json::Value>, String> {
    let product_selector = config["product_selector"].as_str().unwrap_or(".product, [data-product], article");
    let price_sel = config["price_selector"].as_str().unwrap_or(".price");
    let title_sel = config["title_selector"].as_str().unwrap_or("h2, h3, .title");
    let image_sel = config["image_selector"].as_str().unwrap_or("img");
    
    let mut products = Vec::new();
    
    // Split HTML by product selector
    let parts: Vec<&str> = html.split(product_selector).collect();
    for part in parts.iter().skip(1) { // Skip content before first product
        let chunk = &part[..5000.min(part.len())];
        
        let price = extract_price_from_html(chunk, config).unwrap_or(0.0);
        let title = extract_text_from_html(chunk, title_sel).unwrap_or_default();
        let image = extract_attr_from_html(chunk, image_sel, "src").unwrap_or_default();
        
        if !title.is_empty() && price > 0.0 {
            products.push(serde_json::json!({
                "title": title,
                "current_price": {
                    "price": price,
                    "currency": "USD",
                    "source": "html",
                },
                "image_url": image,
            }));
        }
    }
    
    Ok(products)
}

fn get_field_f64(value: &Value, field: &str) -> Option<f64> {
    if let Value::Map(entries) = value {
        for (k, v) in entries {
            if let Value::String(key) = k {
                if key == field {
                    return match v {
                        Value::Float(f) => Some(*f),
                        Value::Int(i) => Some(*i as f64),
                        _ => None,
                    };
                }
            }
        }
    }
    None
}

fn value_to_json(value: &Value) -> Result<serde_json::Value, String> {
    match value {
        Value::Map(entries) => {
            let mut map = serde_json::Map::new();
            for (k, v) in entries {
                let key = match k {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                };
                map.insert(key, value_to_json(v)?);
            }
            Ok(serde_json::Value::Object(map))
        }
        Value::Array(items) => {
            let arr: Result<Vec<_>, _> = items.iter().map(|v| value_to_json(v)).collect();
            Ok(serde_json::Value::Array(arr?))
        }
        Value::String(s) => Ok(serde_json::Value::String(s.clone())),
        Value::Float(f) => Ok(serde_json::json!(f)),
        Value::Int(i) => Ok(serde_json::json!(i)),
        Value::Bool(b) => Ok(serde_json::Value::Bool(*b)),
        Value::Nil => Ok(serde_json::Value::Null),
        _ => Ok(serde_json::Value::String(value.to_string())),
    }
}

fn serde_json_to_value(json: &serde_json::Value) -> Value {
    match json {
        serde_json::Value::Null => Value::Nil,
        serde_json::Value::Bool(b) => Value::Bool(*b),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Value::Int(i as i128)
            } else if let Some(f) = n.as_f64() {
                Value::Float(f)
            } else {
                Value::Nil
            }
        }
        serde_json::Value::String(s) => Value::String(s.clone()),
        serde_json::Value::Array(arr) => {
            Value::Array(arr.iter().map(serde_json_to_value).collect())
        }
        serde_json::Value::Object(obj) => {
            let entries: Vec<(Value, Value)> = obj.iter().map(|(k, v)| {
                (Value::String(k.clone()), serde_json_to_value(v))
            }).collect();
            Value::Map(entries)
        }
    }
}
```

---

### Task 3: Wire `deals` into `src/stdlib/mod.rs` (5 insertion points)

**File:** Modify: `src/stdlib/mod.rs`

Insert at these exact positions (search for the surrounding lines):

1. Module declaration — after `pub mod db;`:
```rust
pub mod deals;
```

2. `checked_function_exists` — after `"db" => Some(is_known_db_function(function)),`:
```rust
        "deals" => Some(is_known_deals_function(function)),
```

3. Helper function — after `fn is_known_db_function` block:
```rust
fn is_known_deals_function(function: &str) -> bool {
    deals::is_known_function(function)
}
```

4. `dispatch()` routing — after `"db" => db::dispatch(function, args),`:
```rust
        "deals" => deals::dispatch(function, args),
```

5. `dispatch_method()` routing — no method dispatch needed for Phase 1.

---

### Task 4: Create retailer config schema + example configs

**Files:**
- Create: `schemas/tallow/retailer-config.schema.json`
- Create: `configs/tallow/retailers/amazon.json`
- Create: `configs/tallow/retailers/walmart.json`
- Create: `configs/tallow/retailers/homedepot.json`
- Create: `configs/tallow/retailers/lowes.json`
- Create: `configs/tallow/retailers/costco.json`
- Create: `configs/tallow/retailers/target.json`

Schema validates each retailer config. Each config specifies: base_url, deals_page_url, clearance_page_url, CSS selectors for product/price/title/image/was-price/stock, SKU regex pattern, API endpoints map, rate limit, browser requirement flag.

---

### Task 5: Create `examples/dealhunter.tl` — end-to-end deal scraper

**Files:**
- Create: `examples/dealhunter.tl`

A complete Tallow script that:
1. Loads retailer configs
2. Scrapes each retailer's deals page
3. Extracts DealProduct structs
4. Detects price anomalies
5. Outputs JSONL file of deals and alerts

Uses Tallow's `@legal` annotation for compliance, `fetch()` for HTTP, `deals.*` for deal primitives.
