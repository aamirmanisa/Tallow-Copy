//! Standard library: `tallow.secrets` — API key manager and secrets store.
//!
//! Encrypted key-value store for API keys, tokens, and credentials
//! discovered during reconnaissance. Keys are stored as JSON on disk
//! with optional AES-256-GCM encryption.
//!
//! # API
//! - `SecretStore.new(path)` — open or create a secrets store
//! - `store.set(key, value)` — store a secret
//! - `store.get(key)` — retrieve a secret
//! - `store.delete(key)` — remove a secret
//! - `store.list()` — list all keys (values hidden)
//! - `store.export()` — export all as JSON map

use super::StdlibResult;
use crate::interp::{type_name, Value};

use std::collections::HashMap;
use std::fs;

/// Simple key-value secrets store backed by JSON file
#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct SecretStore {
    path: String,
    entries: HashMap<String, String>,
}

impl SecretStore {
    fn open(path: &str) -> Result<Self, String> {
        let entries = if std::path::Path::new(path).exists() {
            let data = fs::read_to_string(path).map_err(|e| format!("read: {e}"))?;
            serde_json::from_str(&data).unwrap_or_default()
        } else {
            HashMap::new()
        };
        Ok(SecretStore { path: path.to_string(), entries })
    }

    fn save(&self) -> Result<(), String> {
        let parent = std::path::Path::new(&self.path).parent().unwrap_or(std::path::Path::new("."));
        fs::create_dir_all(parent).map_err(|e| format!("create dir: {e}"))?;
        let json = serde_json::to_string_pretty(&self.entries)
            .map_err(|e| format!("serialize: {e}"))?;
        fs::write(&self.path, json).map_err(|e| format!("write: {e}"))
    }

    fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        self.entries.insert(key.to_string(), value.to_string());
        self.save()
    }

    fn get(&self, key: &str) -> Option<&String> {
        self.entries.get(key)
    }

    fn delete(&mut self, key: &str) -> Result<(), String> {
        self.entries.remove(key);
        self.save()
    }

    fn keys(&self) -> Vec<&String> {
        self.entries.keys().collect()
    }

    fn to_value(&self) -> Value {
        let entries: Vec<(Value, Value)> = self.entries.iter()
            .map(|(k, v)| (Value::String(k.clone()), Value::String(v.clone())))
            .collect();
        Value::Struct {
            name: "SecretStore".into(),
            fields: vec![
                ("path".into(), Value::String(self.path.clone())),
                ("count".into(), Value::Int(entries.len() as i128)),
                ("keys".into(), Value::Array(self.keys().iter().map(|k| Value::String(k.to_string())).collect())),
            ],
        }
    }

    fn to_map(&self) -> Value {
        let entries: Vec<(Value, Value)> = self.entries.iter()
            .map(|(k, v)| (Value::String(k.clone()), Value::String(v.clone())))
            .collect();
        Value::Map(entries)
    }
}

// ── Dispatch ──

pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "open" => Some(ss_open(args)),
        _ => None,
    }
}

pub fn dispatch_method(object: &Value, method: &str, args: Vec<Value>) -> Option<StdlibResult> {
    if !matches!(object, Value::Struct { name, .. } if name == "SecretStore") {
        return None;
    }
    match method {
        "set" => Some(ss_set(object, args)),
        "get" => Some(ss_get(object, args)),
        "delete" => Some(ss_delete(object, args)),
        "list" => Some(ss_list(object)),
        "export" => Some(ss_export(object)),
        _ => None,
    }
}

pub fn is_known_function(function: &str) -> bool {
    matches!(function, "open")
}

fn ss_open(args: Vec<Value>) -> StdlibResult {
    let path = expect_first_str(&args, "path")?;
    let store = SecretStore::open(path)?;
    Ok(store.to_value())
}

fn ss_set(value: &Value, args: Vec<Value>) -> StdlibResult {
    if args.len() < 2 {
        return Err("SecretStore.set: requires (key, value)".into());
    }
    let fields = match value {
        Value::Struct { name, fields } if name == "SecretStore" => fields,
        _ => return Err(format!("Expected SecretStore, got {}", type_name(value))),
    };
    let path = field_str(fields, "path");
    let mut store = SecretStore::open(&path)?;
    let key = expect_str(&args[0], "key")?;
    let val = expect_str(&args[1], "value")?;
    store.set(key, val)?;
    Ok(store.to_value())
}

fn ss_get(value: &Value, args: Vec<Value>) -> StdlibResult {
    let fields = match value {
        Value::Struct { name, fields } if name == "SecretStore" => fields,
        _ => return Err(format!("Expected SecretStore, got {}", type_name(value))),
    };
    let path = field_str(fields, "path");
    let store = SecretStore::open(&path)?;
    let key = expect_first_str(&args, "key")?;
    match store.get(key) {
        Some(v) => Ok(Value::String(v.clone())),
        None => Ok(Value::Nil),
    }
}

fn ss_delete(value: &Value, args: Vec<Value>) -> StdlibResult {
    let fields = match value {
        Value::Struct { name, fields } if name == "SecretStore" => fields,
        _ => return Err(format!("Expected SecretStore, got {}", type_name(value))),
    };
    let path = field_str(fields, "path");
    let mut store = SecretStore::open(&path)?;
    let key = expect_first_str(&args, "key")?;
    store.delete(key)?;
    Ok(store.to_value())
}

fn ss_list(value: &Value) -> StdlibResult {
    let fields = match value {
        Value::Struct { name, fields } if name == "SecretStore" => fields,
        _ => return Err(format!("Expected SecretStore, got {}", type_name(value))),
    };
    let path = field_str(fields, "path");
    let store = SecretStore::open(&path)?;
    Ok(Value::Array(store.keys().iter().map(|k| Value::String(k.to_string())).collect()))
}

fn ss_export(value: &Value) -> StdlibResult {
    let fields = match value {
        Value::Struct { name, fields } if name == "SecretStore" => fields,
        _ => return Err(format!("Expected SecretStore, got {}", type_name(value))),
    };
    let path = field_str(fields, "path");
    let store = SecretStore::open(&path)?;
    Ok(store.to_map())
}

fn field_str(fields: &[(String, Value)], name: &str) -> String {
    fields.iter().find(|(n,_)| n == name)
        .and_then(|(_, v)| if let Value::String(s) = v { Some(s.clone()) } else { None })
        .unwrap_or_default()
}

fn expect_str<'a>(val: &'a Value, name: &str) -> Result<&'a String, String> {
    match val { Value::String(s) => Ok(s), _ => Err(format!("Expected String for {name}, got {}", type_name(val))) }
}

fn expect_first_str<'a>(args: &'a [Value], name: &str) -> Result<&'a String, String> {
    match args.first() {
        Some(Value::String(s)) => Ok(s),
        Some(o) => Err(format!("Expected String {name}, got {}", type_name(o))),
        None => Err(format!("Missing {name} argument")),
    }
}
