pub mod filesystem;
pub mod copy;
pub mod sync;
pub mod crypto;
pub mod system;
pub mod network;
pub mod cloud;
pub mod security;
pub mod transfers;
pub mod identity;
pub mod oauth;
pub mod lan;
pub mod lan_scan;
pub mod relay;
pub mod wire;
pub mod chat;

use tallow::interp::Value;

/// Extract a string from a tallow Value.
pub fn value_to_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => f.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => format!("{:?}", v),
    }
}

/// Extract a u64 from a tallow Value.
pub fn value_to_u64(v: &Value) -> u64 {
    match v {
        Value::Int(i) => *i as u64,
        Value::Float(f) => *f as u64,
        _ => 0,
    }
}

/// Get a named field from a tallow Value::Struct.
pub fn get_struct_field(v: &Value, field: &str) -> Option<Value> {
    if let Value::Struct { fields, .. } = v {
        fields.iter().find(|(k, _)| k == field).map(|(_, v)| v.clone())
    } else {
        None
    }
}
