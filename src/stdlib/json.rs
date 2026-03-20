//! Standard library: `tallow.json` -- JSON parse/serialize.

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `tallow.json.*` function call.
///
/// Functions already implemented inline in interp.rs (parse/decode,
/// stringify/encode) return None to fall through.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        // Implemented inline in interp.rs — fall through
        "parse" | "decode" | "stringify" | "encode" => None,
        // json.to_string — serialize any Value to JSON string
        "to_string" => {
            if let Some(val) = args.first() {
                Some(Ok(Value::String(tallow_value_to_json(val))))
            } else {
                Some(Err("json.to_string() requires a value argument".to_string()))
            }
        }
        _ => None,
    }
}

/// Dispatch a method call on a `tallow.json` object (e.g., JsonValue).
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

/// Serialize a Tallow Value to a JSON string.
///
/// Handles all Value variants including privacy types (redacted in output).
fn tallow_value_to_json(val: &Value) -> String {
    match val {
        Value::Nil => "null".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Int(n) => n.to_string(),
        Value::Float(f) => {
            if f.is_nan() || f.is_infinite() {
                "null".to_string()
            } else {
                format!("{f}")
            }
        }
        Value::String(s) => format!(
            "\"{}\"",
            s.replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('\n', "\\n")
                .replace('\r', "\\r")
                .replace('\t', "\\t")
        ),
        Value::Array(items) => {
            let inner: Vec<String> = items.iter().map(tallow_value_to_json).collect();
            format!("[{}]", inner.join(","))
        }
        Value::Map(pairs) => {
            let entries: Vec<String> = pairs
                .iter()
                .map(|(k, v)| format!("{}:{}", tallow_value_to_json(k), tallow_value_to_json(v)))
                .collect();
            format!("{{{}}}", entries.join(","))
        }
        Value::Struct { name: _, fields } => {
            let entries: Vec<String> = fields
                .iter()
                .map(|(k, v)| format!("\"{}\":{}", k, tallow_value_to_json(v)))
                .collect();
            format!("{{{}}}", entries.join(","))
        }
        Value::Ok(inner) => tallow_value_to_json(inner),
        Value::Err(inner) => format!("{{\"error\":{}}}", tallow_value_to_json(inner)),
        Value::Enum {
            variant, fields, ..
        } => {
            if fields.is_empty() {
                format!("\"{}\"", variant)
            } else {
                let f: Vec<String> = fields
                    .iter()
                    .map(|(k, v)| format!("\"{}\":{}", k, tallow_value_to_json(v)))
                    .collect();
                format!("{{\"{}\":{{{}}}}}", variant, f.join(","))
            }
        }
        Value::Private(_) => "\"[REDACTED]\"".to_string(),
        Value::Secret(_) => "\"[REDACTED]\"".to_string(),
        _ => "null".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_string_nil() {
        let result = tallow_value_to_json(&Value::Nil);
        assert_eq!(result, "null");
    }

    #[test]
    fn to_string_bool() {
        assert_eq!(tallow_value_to_json(&Value::Bool(true)), "true");
        assert_eq!(tallow_value_to_json(&Value::Bool(false)), "false");
    }

    #[test]
    fn to_string_int() {
        assert_eq!(tallow_value_to_json(&Value::Int(42)), "42");
        assert_eq!(tallow_value_to_json(&Value::Int(-7)), "-7");
    }

    #[test]
    fn to_string_float() {
        assert_eq!(tallow_value_to_json(&Value::Float(3.14)), "3.14");
        assert_eq!(tallow_value_to_json(&Value::Float(f64::NAN)), "null");
        assert_eq!(tallow_value_to_json(&Value::Float(f64::INFINITY)), "null");
    }

    #[test]
    fn to_string_string() {
        assert_eq!(
            tallow_value_to_json(&Value::String("hello".into())),
            "\"hello\""
        );
        assert_eq!(
            tallow_value_to_json(&Value::String("a\"b".into())),
            "\"a\\\"b\""
        );
    }

    #[test]
    fn to_string_array() {
        let arr = Value::Array(vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
        assert_eq!(tallow_value_to_json(&arr), "[1,2,3]");
    }

    #[test]
    fn to_string_map() {
        let map = Value::Map(vec![(
            Value::String("key".into()),
            Value::String("val".into()),
        )]);
        assert_eq!(tallow_value_to_json(&map), "{\"key\":\"val\"}");
    }

    #[test]
    fn to_string_struct() {
        let s = Value::Struct {
            name: "Config".into(),
            fields: vec![("port".into(), Value::Int(8080))],
        };
        assert_eq!(tallow_value_to_json(&s), "{\"port\":8080}");
    }

    #[test]
    fn to_string_privacy_redacted() {
        let p = Value::Private(Box::new(Value::String("secret@mail.com".into())));
        assert_eq!(tallow_value_to_json(&p), "\"[REDACTED]\"");
        let s = Value::Secret(Box::new(Value::String("api-key-123".into())));
        assert_eq!(tallow_value_to_json(&s), "\"[REDACTED]\"");
    }

    #[test]
    fn dispatch_to_string_works() {
        let result = dispatch("to_string", vec![Value::Int(42)]);
        assert!(result.is_some());
        let val = result.unwrap().unwrap();
        match val {
            Value::String(s) => assert_eq!(s, "42"),
            other => panic!("expected String, got: {}", other.as_string()),
        }
    }

    #[test]
    fn dispatch_to_string_no_args() {
        let result = dispatch("to_string", vec![]);
        assert!(result.is_some());
        assert!(result.unwrap().is_err());
    }
}
