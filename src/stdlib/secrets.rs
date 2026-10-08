//! Standard library: `tallow.secrets` — API key manager and secrets store.
//!
//! Persistent key-value store for API keys, tokens, and credentials
//! discovered during reconnaissance. Backed by JSON on disk.
//!
//! # At-rest obfuscation (NOT encryption)
//! Values are XOR-obfuscated with a fixed key and base64-encoded before being
//! written to disk (prefixed `obf:`). This only prevents casual plaintext
//! inspection — it is NOT encryption and provides no real confidentiality
//! against anyone who has the binary or the key. Do not store high-value
//! credentials here; use OS keyring tooling for those. Legacy plaintext values
//! from older stores are read transparently.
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

// ── At-rest obfuscation (NOT encryption) ─────────────────────────────────
// Values are XOR-mangled with a fixed key and base64-encoded before hitting
// disk. This stops casual plaintext inspection only; it is not encryption.

/// Prefix marking obfuscated values on disk (legacy plaintext values lack it).
const OBF_PREFIX: &str = "obf:";
/// Fixed XOR key — obfuscation only, never a real secret.
const OBF_KEY: &[u8] = b"tallow-secrets-obf-v1";

fn obfuscate(value: &str) -> String {
    use base64::Engine;
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    for (i, b) in bytes.iter().enumerate() {
        out.push(b ^ OBF_KEY[i % OBF_KEY.len()]);
    }
    format!(
        "{OBF_PREFIX}{}",
        base64::engine::general_purpose::STANDARD.encode(out)
    )
}

fn deobfuscate(value: &str) -> String {
    if let Some(rest) = value.strip_prefix(OBF_PREFIX) {
        use base64::Engine;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(rest)
            .unwrap_or_default();
        let plain: Vec<u8> = bytes
            .iter()
            .enumerate()
            .map(|(i, b)| b ^ OBF_KEY[i % OBF_KEY.len()])
            .collect();
        String::from_utf8_lossy(&plain).into_owned()
    } else {
        // Legacy plaintext value written by an older version.
        value.to_string()
    }
}

impl SecretStore {
    fn open(path: &str) -> Result<Self, String> {
        let entries = if std::path::Path::new(path).exists() {
            let data = fs::read_to_string(path).map_err(|e| format!("read: {e}"))?;
            let parsed: HashMap<String, String> =
                serde_json::from_str(&data).unwrap_or_default();
            parsed
                .into_iter()
                .map(|(k, v)| (k, deobfuscate(&v)))
                .collect()
        } else {
            HashMap::new()
        };
        Ok(SecretStore { path: path.to_string(), entries })
    }

    fn save(&self) -> Result<(), String> {
        let parent = std::path::Path::new(&self.path).parent().unwrap_or(std::path::Path::new("."));
        fs::create_dir_all(parent).map_err(|e| format!("create dir: {e}"))?;
        let obfuscated: HashMap<String, String> = self
            .entries
            .iter()
            .map(|(k, v)| (k.clone(), obfuscate(v)))
            .collect();
        let json = serde_json::to_string_pretty(&obfuscated)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obfuscation_round_trips() {
        // ASCII values
        let plain = "sk_live_abc123";
        let obf = obfuscate(plain);
        assert!(obf.starts_with("obf:"), "values must be marked obfuscated");
        assert!(!obf.contains(plain), "plaintext must not appear on disk");
        assert_eq!(deobfuscate(&obf), plain);

        // Multi-byte UTF-8 values (XOR + base64 must round-trip byte-exact)
        let unicode = "token-é-🔑";
        assert_eq!(deobfuscate(&obfuscate(unicode)), unicode);
    }

    #[test]
    fn legacy_plaintext_reads_transparently() {
        let legacy = "plain-ole-value";
        assert_eq!(deobfuscate(legacy), legacy);
    }

    #[test]
    fn store_save_load_round_trip() {
        let dir = std::env::temp_dir().join(format!("tallow-secrets-test-{}", uuid::Uuid::new_v4()));
        let path = dir.join("secrets.json");
        let path_str = path.to_str().unwrap().to_string();

        let mut store = SecretStore::open(&path_str).unwrap();
        store.set("api_key", "sk_test_123").unwrap();
        store.set("note", "héllo-🔑").unwrap();
        assert_eq!(store.get("api_key").map(|s| s.as_str()), Some("sk_test_123"));

        // Reload from disk — values must survive obfuscation round-trip
        let reloaded = SecretStore::open(&path_str).unwrap();
        assert_eq!(reloaded.get("api_key").map(|s| s.as_str()), Some("sk_test_123"));
        assert_eq!(reloaded.get("note").map(|s| s.as_str()), Some("héllo-🔑"));

        // On-disk form must not contain the plaintext values
        let raw = fs::read_to_string(&path_str).unwrap();
        assert!(!raw.contains("sk_test_123"), "plaintext must not be written to disk");

        let _ = fs::remove_dir_all(&dir);
    }
}
