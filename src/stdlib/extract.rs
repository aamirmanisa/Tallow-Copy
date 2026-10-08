//! Standard library: `tallow.extract` — structured data extraction from pages.
//!
//! Extracts structured data from HTML/text using regex patterns, CSS selectors
//! (via scraper), and common data schemas (products, articles, profiles, serp).
//!
//! # API
//! - `Extract.schema(html, schema_name)` — extract using predefined schema
//! - `Extract.pattern(html, pattern)` — extract using custom regex pattern
//! - `Extract.jsonld(html)` — extract JSON-LD structured data
//! - `Extract.all(html)` — extract all known schemas at once

use super::StdlibResult;
use crate::interp::{type_name, Value};

use regex::Regex;

#[derive(Debug, Clone)]
struct ExtractionField {
    name: String,
    pattern: String,        // regex pattern
    attribute: String,      // "text" | "href" | "src" | "content"
}

#[derive(Debug, Clone)]
#[allow(dead_code)] // schema fields kept for future pattern-matching API
struct ExtractionSchema {
    name: String,
    selector: String,       // CSS selector for container
    fields: Vec<ExtractionField>,
}

fn schemas() -> Vec<ExtractionSchema> {
    vec![
        // Product schema
        ExtractionSchema {
            name: "product".into(),
            selector: "".into(),
            fields: vec![
                ExtractionField { name: "title".into(), pattern: r#"<h[1-3][^>]*>(.*?)</h[1-3]>"#.into(), attribute: "text".into() },
                ExtractionField { name: "price".into(), pattern: r#"[\$£€]\s*([0-9,]+\.[0-9]{2})"#.into(), attribute: "text".into() },
                ExtractionField { name: "description".into(), pattern: r#"<p[^>]*>(.*?)</p>"#.into(), attribute: "text".into() },
                ExtractionField { name: "image".into(), pattern: r#"<img[^>]*src="([^"]*)"[^>]*>"#.into(), attribute: "src".into() },
                ExtractionField { name: "sku".into(), pattern: r#"(?:sku|product.?id|item.?number)[\s:]*(?i)([A-Z0-9-]{4,})"#.into(), attribute: "text".into() },
            ],
        },
        // Article schema
        ExtractionSchema {
            name: "article".into(),
            selector: "".into(),
            fields: vec![
                ExtractionField { name: "title".into(), pattern: r#"<h[1-2][^>]*>(.*?)</h[1-2]>"#.into(), attribute: "text".into() },
                ExtractionField { name: "author".into(), pattern: r#"by\s+([A-Z][a-z]+ [A-Z][a-z]+)"#.into(), attribute: "text".into() },
                ExtractionField { name: "date".into(), pattern: r#"(\d{4}-\d{2}-\d{2}|\d{1,2}\s+\w+\s+\d{4})"#.into(), attribute: "text".into() },
                ExtractionField { name: "body".into(), pattern: r#"<article[^>]*>(.*?)</article>"#.into(), attribute: "text".into() },
                ExtractionField { name: "image".into(), pattern: r#"<img[^>]*src="([^"]*)"[^>]*>"#.into(), attribute: "src".into() },
            ],
        },
        // Profile/person schema
        ExtractionSchema {
            name: "profile".into(),
            selector: "".into(),
            fields: vec![
                ExtractionField { name: "name".into(), pattern: r#"<h[1-3][^>]*>(.*?)</h[1-3]>"#.into(), attribute: "text".into() },
                ExtractionField { name: "email".into(), pattern: r#"([a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,})"#.into(), attribute: "text".into() },
                ExtractionField { name: "phone".into(), pattern: r#"(\+?\d{1,3}[-.\s]?\(?\d{3}\)?[-.\s]?\d{3}[-.\s]?\d{4})"#.into(), attribute: "text".into() },
                ExtractionField { name: "location".into(), pattern: r#"([A-Z][a-z]+,\s*[A-Z]{2})"#.into(), attribute: "text".into() },
                ExtractionField { name: "url".into(), pattern: r#"href="(https?://[^"]*)"#.into(), attribute: "href".into() },
            ],
        },
        // SERP/listing schema
        ExtractionSchema {
            name: "serp".into(),
            selector: "".into(),
            fields: vec![
                ExtractionField { name: "title".into(), pattern: r#"<h3[^>]*><a[^>]*>(.*?)</a></h3>"#.into(), attribute: "text".into() },
                ExtractionField { name: "url".into(), pattern: r#"<h3[^>]*><a[^>]*href="([^"]*)"[^>]*>"#.into(), attribute: "href".into() },
                ExtractionField { name: "snippet".into(), pattern: r#"<div[^>]*class="[^"]*snippet[^"]*"[^>]*>(.*?)</div>"#.into(), attribute: "text".into() },
                ExtractionField { name: "date".into(), pattern: r#"(\d{1,2}\s+\w+\s+\d{4})"#.into(), attribute: "text".into() },
            ],
        },
        // Job listing schema
        ExtractionSchema {
            name: "job".into(),
            selector: "".into(),
            fields: vec![
                ExtractionField { name: "title".into(), pattern: r#"<h[1-3][^>]*>(.*?)</h[1-3]>"#.into(), attribute: "text".into() },
                ExtractionField { name: "company".into(), pattern: r#"(?:company|employer|organization)[\s:]*(?i)([A-Z][A-Za-z &.,()-]{2,50})"#.into(), attribute: "text".into() },
                ExtractionField { name: "location".into(), pattern: r#"([A-Z][a-z]+,\s*[A-Z]{2})"#.into(), attribute: "text".into() },
                ExtractionField { name: "salary".into(), pattern: r#"\$([0-9,]+\s*-\s*[0-9,]+\s*(?:k|K)?)"#.into(), attribute: "text".into() },
            ],
        },
    ]
}

fn extract_schema(html: &str, schema_name: &str) -> Value {
    let schema = schemas().into_iter().find(|s| s.name == schema_name);

    match schema {
        Some(s) => {
            let mut results = Vec::new();
            for field in &s.fields {
                if let Ok(re) = Regex::new(&field.pattern) {
                    let values: Vec<String> = re.captures_iter(html)
                        .filter_map(|caps| caps.get(1))
                        .map(|m| {
                            let mut val = m.as_str().to_string();
                            // Strip HTML tags from text attributes
                            if field.attribute == "text" {
                                let tag_re = Regex::new(r"<[^>]+>").unwrap();
                                val = tag_re.replace_all(&val, "").to_string();
                            }
                            val.trim().to_string()
                        })
                        .filter(|v| !v.is_empty())
                        .take(10)
                        .collect();
                    if values.len() == 1 {
                        results.push((field.name.clone(), Value::String(values[0].clone())));
                    } else if values.len() > 1 {
                        let arr: Vec<Value> = values.into_iter()
                            .map(Value::String)
                            .collect();
                        results.push((field.name.clone(), Value::Array(arr)));
                    }
                }
            }
            Value::Struct {
                name: "Extraction".into(),
                fields: results,
            }
        }
        None => Value::Struct {
            name: "Extraction".into(),
            fields: vec![("error".into(), Value::String(format!("Unknown schema: {schema_name}. Available: product, article, profile, serp, job")))],
        },
    }
}

fn extract_pattern(html: &str, pattern: &str) -> Value {
    let mut results = Vec::new();
    if let Ok(re) = Regex::new(pattern) {
        let tag_re = Regex::new(r"<[^>]+>").unwrap();
        for caps in re.captures_iter(html) {
            if let Some(m) = caps.get(1) {
                let val = tag_re.replace_all(m.as_str(), "").trim().to_string();
                results.push(Value::String(val));
            }
        }
    }
    Value::Array(results)
}

fn extract_jsonld(html: &str) -> Value {
    let re = Regex::new(r#"(?s)<script[^>]*type="application/ld\+json"[^>]*>(.*?)</script>"#).unwrap();
    let mut items = Vec::new();
    for caps in re.captures_iter(html) {
        if let Some(m) = caps.get(1) {
            let json_str = m.as_str().trim().to_string();
            match serde_json::from_str::<serde_json::Value>(&json_str) {
                Ok(val) => items.push(json_to_value(&val)),
                Err(_) => items.push(Value::String(format!("(invalid JSON: first 80 chars) {}", &json_str[..json_str.len().min(80)]))),
            }
        }
    }
    Value::Array(items)
}

fn extract_all(html: &str) -> Value {
    let mut result = Vec::new();
    for schema in schemas() {
        let extraction = extract_schema(html, &schema.name);
        result.push((Value::String(schema.name.clone()), extraction));
    }

    // Also add JSON-LD
    let jsonld = extract_jsonld(html);
    result.push((Value::String("jsonld".into()), jsonld));

    Value::Map(result)
}

fn json_to_value(val: &serde_json::Value) -> Value {
    match val {
        serde_json::Value::Null => Value::Nil,
        serde_json::Value::Bool(b) => Value::Bool(*b),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() { Value::Int(i as i128) }
            else if let Some(f) = n.as_f64() { Value::Float(f) }
            else { Value::String(n.to_string()) }
        }
        serde_json::Value::String(s) => Value::String(s.clone()),
        serde_json::Value::Array(a) => Value::Array(a.iter().map(json_to_value).collect()),
        serde_json::Value::Object(o) => {
            let entries: Vec<(Value, Value)> = o.iter()
                .map(|(k, v)| (Value::String(k.clone()), json_to_value(v)))
                .collect();
            Value::Map(entries)
        }
    }
}

// ── Dispatch ──

pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "schema" => Some(ext_schema(args)),
        "pattern" => Some(ext_pattern(args)),
        "jsonld" => Some(ext_jsonld(args)),
        "all" => Some(ext_all(args)),
        _ => None,
    }
}

pub fn is_known_function(function: &str) -> bool {
    matches!(function, "schema" | "pattern" | "jsonld" | "all")
}

fn ext_schema(args: Vec<Value>) -> StdlibResult {
    if args.len() < 2 {
        return Err("Extract.schema: requires (html, schema_name)".into());
    }
    let html = expect_first_str(&args, "html")?;
    let schema = expect_string(&args[1], "schema_name")?;
    Ok(extract_schema(html, schema))
}

fn ext_pattern(args: Vec<Value>) -> StdlibResult {
    if args.len() < 2 {
        return Err("Extract.pattern: requires (html, pattern)".into());
    }
    let html = expect_first_str(&args, "html")?;
    let pattern = expect_string(&args[1], "pattern")?;
    Ok(extract_pattern(html, pattern))
}

fn ext_jsonld(args: Vec<Value>) -> StdlibResult {
    let html = expect_first_str(&args, "html")?;
    Ok(extract_jsonld(html))
}

fn ext_all(args: Vec<Value>) -> StdlibResult {
    let html = expect_first_str(&args, "html")?;
    Ok(extract_all(html))
}

fn expect_first_str<'a>(args: &'a [Value], name: &str) -> Result<&'a String, String> {
    match args.first() {
        Some(Value::String(s)) => Ok(s),
        Some(o) => Err(format!("Expected String {name}, got {}", type_name(o))),
        None => Err(format!("Missing {name} argument")),
    }
}

fn expect_string<'a>(val: &'a Value, name: &str) -> Result<&'a String, String> {
    match val {
        Value::String(s) => Ok(s),
        _ => Err(format!("Expected String for {name}, got {}", type_name(val))),
    }
}
