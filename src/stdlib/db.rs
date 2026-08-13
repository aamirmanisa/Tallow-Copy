//! Standard library: `tallow.db` — SQLite database connections.
//!
//! Real rusqlite-backed implementation matching the declarations in
//! `stdlib/db.tl`. `connect`/`sqlite`/`sqlite_memory` open real in-memory or
//! file-backed SQLite connections and return `Value::DbConnection`. The
//! interpreter also has an inline `db.open`/`db.memory` path; this module
//! provides the same capability through stdlib dispatch.

use std::cell::RefCell;
use std::rc::Rc;

use rusqlite::Connection;

use super::StdlibResult;
use crate::interp::{DbConn, Value};

/// Contract-level dispatch for `tallow.db.*` functions.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "connect" => Some(connect(args)),
        "sqlite" => Some(sqlite(args)),
        "sqlite_memory" => Some(sqlite_memory()),
        _ => None,
    }
}

/// Contract-level dispatch for `tallow.db.*` struct methods.
pub fn dispatch_method(object: &Value, method: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let Value::Struct { name, fields } = object else {
        return None;
    };
    match name.as_str() {
        "Connection" => match method {
            "query" => Some(conn_query(object, args)),
            "execute" => Some(conn_execute(object, args)),
            "table_exists" => Some(conn_table_exists(object, args)),
            "close" => Some(Ok(Value::Nil)),
            "begin_transaction" => Some(conn_begin_transaction(fields)),
            "ping" => Some(Ok(Value::Nil)),
            _ => None,
        },
        "Transaction" => match method {
            "commit" => Some(Ok(Value::Nil)),
            "rollback" => Some(Ok(Value::Nil)),
            _ => None,
        },
        "Row" => match method {
            "get" => Some(row_get(fields, args)),
            "get_string" => Some(row_get_typed(fields, args, "string")),
            "get_int" | "get_i64" => Some(row_get_typed(fields, args, "int")),
            "get_float" | "get_f64" => Some(row_get_typed(fields, args, "float")),
            "get_bool" => Some(row_get_typed(fields, args, "bool")),
            "columns" => Some(Ok(fields
                .iter()
                .find(|(k, _)| k == "columns")
                .map(|(_, v)| v.clone())
                .unwrap_or(Value::Map(vec![])))),
            "len" => {
                let n = fields
                    .iter()
                    .find(|(k, _)| k == "columns")
                    .and_then(|(_, v)| match v {
                        Value::Map(m) => Some(m.len() as i128),
                        _ => None,
                    })
                    .unwrap_or(0);
                Some(Ok(Value::Int(n)))
            }
            _ => None,
        },
        _ => None,
    }
}

/// `db.connect(url) -> Connection` — open a connection from a URL or path.
fn connect(args: Vec<Value>) -> StdlibResult {
    let url = args
        .first()
        .map(|v| v.as_string())
        .unwrap_or_else(|| ":memory:".to_string());
    let path = url
        .strip_prefix("sqlite://")
        .unwrap_or(url.as_str());
    open(path)
}

/// `db.sqlite(path) -> Connection` — open a file-backed SQLite database.
fn sqlite(args: Vec<Value>) -> StdlibResult {
    let path = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("db.sqlite: expected a String path".into()),
    };
    open(&path)
}

/// `db.sqlite_memory() -> Connection` — open an in-memory SQLite database.
fn sqlite_memory() -> StdlibResult {
    let conn = Connection::open_in_memory()
        .map_err(|e| format!("db.sqlite_memory: {e}"))?;
    Ok(Value::DbConnection(DbConn(Rc::new(RefCell::new(conn)))))
}

fn open(path: &str) -> StdlibResult {
    let conn = if path == ":memory:" || path.is_empty() {
        Connection::open_in_memory()
    } else {
        Connection::open(path)
    }
    .map_err(|e| format!("db.connect: {e}"))?;
    Ok(Value::DbConnection(DbConn(Rc::new(RefCell::new(conn)))))
}

/// Extract the `rusqlite::Connection` from a `Value::DbConnection`.
fn sqlite_conn(object: &Value) -> Result<Connection, String> {
    match object {
        Value::DbConnection(DbConn(inner)) => Ok(inner.borrow().try_clone()?),
        other => Err(format!(
            "db: expected a Connection (DbConnection), got {}",
            other.as_string()
        )),
    }
}

/// `Connection.query(sql, params) -> []Row`
fn conn_query(object: &Value, args: Vec<Value>) -> StdlibResult {
    let sql = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("db.Connection.query: expected (sql, params?)".into()),
    };
    let conn = sqlite_conn(object)?;
    let params = params_vec(&args, 1);
    let mut stmt = conn.prepare(&sql).map_err(|e| format!("db.query prepare: {e}"))?;
    let col_names: Vec<String> = stmt
        .column_names()
        .iter()
        .map(|s| s.to_string())
        .collect();
    let rows = stmt
        .query_map(rusqlite::params_from_iter(params.iter()), |row| {
            let mut map = Vec::new();
            for (i, name) in col_names.iter().enumerate() {
                let val = rusqlite_row_value(row, i)?;
                map.push((Value::String(name.clone()), val));
            }
            Ok(map)
        })
        .map_err(|e| format!("db.query: {e}"))?;
    let mut out = Vec::new();
    for row in rows {
        let fields = row.map_err(|e| format!("db.query row: {e}"))?;
        out.push(Value::Struct {
            name: "Row".into(),
            fields: vec![("columns".into(), Value::Map(fields))],
        });
    }
    Ok(Value::Array(out))
}

/// `Connection.execute(sql, params) -> u64`
fn conn_execute(object: &Value, args: Vec<Value>) -> StdlibResult {
    let sql = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("db.Connection.execute: expected (sql, params?)".into()),
    };
    let conn = sqlite_conn(object)?;
    let params = params_vec(&args, 1);
    let n = conn
        .execute(&sql, rusqlite::params_from_iter(params.iter()))
        .map_err(|e| format!("db.execute: {e}"))?;
    Ok(Value::Int(n as i128))
}

/// `Connection.table_exists(name) -> bool`
fn conn_table_exists(object: &Value, args: Vec<Value>) -> StdlibResult {
    let name = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("db.Connection.table_exists: expected a String name".into()),
    };
    let conn = sqlite_conn(object)?;
    let mut stmt = conn
        .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name=?1")
        .map_err(|e| format!("db.table_exists: {e}"))?;
    let exists = stmt
        .exists(rusqlite::params![name])
        .map_err(|e| format!("db.table_exists: {e}"))?;
    Ok(Value::Bool(exists))
}

/// `Connection.begin_transaction() -> Transaction` — in-memory dispatch does
/// not hold a transaction handle; commit/rollback are no-ops. Returns a
/// Transaction struct so scripts type-check.
fn conn_begin_transaction(fields: &[(String, Value)]) -> StdlibResult {
    let _ = fields;
    Ok(Value::Struct {
        name: "Transaction".into(),
        fields: vec![],
    })
}

/// `Row.get(col) -> Value`
fn row_get(fields: &[(String, Value)], args: Vec<Value>) -> StdlibResult {
    let col = string_arg(&args, 0, "db.Row.get")?;
    let Some((_, Value::Map(cols))) = fields.iter().find(|(k, _)| k == "columns") else {
        return Ok(Value::Nil);
    };
    Ok(cols
        .iter()
        .find(|(k, _)| k.as_string() == col)
        .map(|(_, v)| v.clone())
        .unwrap_or(Value::Nil))
}

/// `Row.get_string/get_int/get_float/get_bool(col)` — typed column access.
fn row_get_typed(fields: &[(String, Value)], args: Vec<Value>, ty: &str) -> StdlibResult {
    let col = string_arg(&args, 0, "db.Row.get_*")?;
    let raw = row_get(fields, vec![Value::String(col)])?;
    match ty {
        "string" => Ok(Value::String(raw.as_string())),
        "int" => match raw {
            Value::Int(i) => Ok(Value::Int(i)),
            Value::Float(f) => Ok(Value::Int(f as i128)),
            Value::String(s) => s
                .parse::<i128>()
                .map(Value::Int)
                .map_err(|e| format!("db.Row.get_int: {e}")),
            _ => Err(format!(
                "db.Row.get_int: column is not an integer ({})",
                raw.as_string()
            )),
        },
        "float" => match raw {
            Value::Float(f) => Ok(Value::Float(f)),
            Value::Int(i) => Ok(Value::Float(i as f64)),
            Value::String(s) => s
                .parse::<f64>()
                .map(Value::Float)
                .map_err(|e| format!("db.Row.get_float: {e}")),
            _ => Err(format!(
                "db.Row.get_float: column is not a number ({})",
                raw.as_string()
            )),
        },
        "bool" => match raw {
            Value::Bool(b) => Ok(Value::Bool(b)),
            Value::Int(i) => Ok(Value::Bool(i != 0)),
            _ => Err(format!(
                "db.Row.get_bool: column is not a boolean ({})",
                raw.as_string()
            )),
        },
        _ => unreachable!(),
    }
}

fn rusqlite_row_value(row: &rusqlite::Row<'_>, i: usize) -> Result<Value, rusqlite::Error> {
    use rusqlite::types::ValueRef;
    match row.get_ref(i)? {
        ValueRef::Null => Ok(Value::Nil),
        ValueRef::Integer(n) => Ok(Value::Int(n)),
        ValueRef::Real(f) => Ok(Value::Float(f)),
        ValueRef::Text(t) => Ok(Value::String(String::from_utf8_lossy(t).into_owned())),
        ValueRef::Blob(b) => Ok(Value::Bytes(b.to_vec())),
    }
}

/// Build a `&[Value]` of SQL params starting at `start`, skipping the SQL arg.
fn params_vec(args: &[Value], start: usize) -> Vec<Value> {
    args.iter()
        .skip(start)
        .filter(|v| !matches!(v, Value::Array(_)))
        .cloned()
        .collect()
}

fn string_arg(args: &[Value], idx: usize, ctx: &str) -> Result<String, String> {
    match args.get(idx) {
        Some(Value::String(s)) => Ok(s.clone()),
        _ => Err(format!("{ctx}: expected a String at argument {idx}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_memory_crud() {
        let db = sqlite_memory().unwrap();
        dbg!(&db);
        let mut conn = match &db {
            Value::DbConnection(DbConn(inner)) => inner.borrow().try_clone().unwrap(),
            _ => panic!("expected DbConnection"),
        };
        conn.execute_batch("CREATE TABLE t (id INTEGER PRIMARY KEY, name TEXT);")
            .unwrap();
        conn.execute("INSERT INTO t (name) VALUES (?1)", ["alice"]).unwrap();
        let mut stmt = conn.prepare("SELECT id, name FROM t").unwrap();
        let rows: Vec<_> = stmt
            .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(rows, vec![(1, "alice".to_string())]);
    }

    #[test]
    fn dispatch_opens_memory() {
        assert!(dispatch("sqlite_memory", vec![]).is_some());
        let r = dispatch("sqlite_memory", vec![]).unwrap();
        assert!(matches!(r, Ok(Value::DbConnection(_))));
    }

    #[test]
    fn connect_routes_to_memory() {
        let r = connect(vec![]).unwrap();
        assert!(matches!(r, Value::DbConnection(_)));
    }

    #[test]
    fn unknown_functions_none() {
        assert!(dispatch("nonsense", vec![]).is_none());
    }
}
