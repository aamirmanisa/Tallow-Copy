//! Standard library: `tallow.regex` -- Regular expressions.
//!
//! Uses the `regex` crate for linear-time matching (no ReDoS).
//! All functions compile patterns via `regex::Regex::new()`.

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `tallow.regex.*` function call.
///
/// All functions are intercepted here -- the broken inline interp.rs
/// implementations (which used string contains, not real regex) are now dead code.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "new" => Some(regex_new(args)),
        "is_match" => Some(regex_is_match(args)),
        "find" => Some(regex_find(args)),
        "replace" => Some(regex_replace(args)),
        _ => None,
    }
}

/// Dispatch a method call on a Regex struct.
pub fn dispatch_method(object: &Value, method: &str, args: Vec<Value>) -> Option<StdlibResult> {
    if let Value::Struct { name, fields } = object {
        if name != "Regex" {
            return None;
        }
        let pattern = fields
            .iter()
            .find(|(k, _)| k == "pattern")
            .and_then(|(_, v)| if let Value::String(s) = v { Some(s.clone()) } else { None })
            .unwrap_or_default();

        match method {
            "is_match" => {
                let text = args.first().map(|v| v.as_string()).unwrap_or_default();
                match regex::Regex::new(&pattern) {
                    Ok(re) => Some(Ok(Value::Bool(re.is_match(&text)))),
                    Err(e) => Some(Err(format!("regex error: {e}"))),
                }
            }
            "find" => {
                let text = args.first().map(|v| v.as_string()).unwrap_or_default();
                match regex::Regex::new(&pattern) {
                    Ok(re) => match re.find(&text) {
                        Some(m) => Some(Ok(Value::Struct {
                            name: "RegexMatch".to_string(),
                            fields: vec![
                                ("matched".to_string(), Value::String(m.as_str().to_string())),
                                ("start".to_string(), Value::Int(m.start() as i128)),
                                ("end".to_string(), Value::Int(m.end() as i128)),
                            ],
                        })),
                        None => Some(Ok(Value::Nil)),
                    },
                    Err(e) => Some(Err(format!("regex error: {e}"))),
                }
            }
            "replace" => {
                let text = args.first().map(|v| v.as_string()).unwrap_or_default();
                let replacement = args.get(1).map(|v| v.as_string()).unwrap_or_default();
                match regex::Regex::new(&pattern) {
                    Ok(re) => Some(Ok(Value::String(re.replace_all(&text, replacement.as_str()).to_string()))),
                    Err(e) => Some(Err(format!("regex error: {e}"))),
                }
            }
            _ => None,
        }
    } else {
        None
    }
}

fn regex_new(args: Vec<Value>) -> StdlibResult {
    let pattern = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("regex.new expects a pattern string".into()),
    };
    // Validate the pattern compiles
    match regex::Regex::new(&pattern) {
        Ok(_) => Ok(Value::Struct {
            name: "Regex".to_string(),
            fields: vec![("pattern".to_string(), Value::String(pattern))],
        }),
        Err(e) => Ok(Value::Err(Box::new(Value::String(format!("regex error: {e}"))))),
    }
}

fn regex_is_match(args: Vec<Value>) -> StdlibResult {
    let pattern = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("regex.is_match expects (pattern, text)".into()),
    };
    let text = match args.get(1) {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("regex.is_match expects (pattern, text)".into()),
    };
    match regex::Regex::new(&pattern) {
        Ok(re) => Ok(Value::Bool(re.is_match(&text))),
        Err(e) => Ok(Value::Err(Box::new(Value::String(format!("regex error: {e}"))))),
    }
}

fn regex_find(args: Vec<Value>) -> StdlibResult {
    let pattern = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("regex.find expects (pattern, text)".into()),
    };
    let text = match args.get(1) {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("regex.find expects (pattern, text)".into()),
    };
    match regex::Regex::new(&pattern) {
        Ok(re) => match re.find(&text) {
            Some(m) => Ok(Value::Struct {
                name: "RegexMatch".to_string(),
                fields: vec![
                    ("matched".to_string(), Value::String(m.as_str().to_string())),
                    ("start".to_string(), Value::Int(m.start() as i128)),
                    ("end".to_string(), Value::Int(m.end() as i128)),
                ],
            }),
            None => Ok(Value::Nil),
        },
        Err(e) => Ok(Value::Err(Box::new(Value::String(format!("regex error: {e}"))))),
    }
}

fn regex_replace(args: Vec<Value>) -> StdlibResult {
    let pattern = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("regex.replace expects (pattern, text, replacement)".into()),
    };
    let text = match args.get(1) {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("regex.replace expects (pattern, text, replacement)".into()),
    };
    let replacement = match args.get(2) {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("regex.replace expects (pattern, text, replacement)".into()),
    };
    match regex::Regex::new(&pattern) {
        Ok(re) => Ok(Value::String(re.replace_all(&text, replacement.as_str()).to_string())),
        Err(e) => Ok(Value::Err(Box::new(Value::String(format!("regex error: {e}"))))),
    }
}
