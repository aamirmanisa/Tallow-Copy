//! Agent Observability — OTel-compatible span generation and event sourcing.
//!
//! Provides:
//! - OTel span types (OtelSpan, SpanKind, SpanStatus, SpanEvent) with OTLP/JSON export
//! - SpanBuffer for buffered span collection and batch export
//! - EventStore for append-only event sourcing backed by SQLite
//! - AgentEvent for immutable state transition records with monotonic sequence numbers
//!
//! OTel spans are compatible with any OTLP/JSON receiver (Jaeger, Zipkin, Grafana Tempo).
//! EventStore provides the crash-replay audit trail for every agent state transition.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::Connection;

// ── Helpers ────────────────────────────────────────────────────────────────

/// Generate a 32 hex char trace ID (16 random bytes).
pub fn generate_trace_id() -> String {
    let mut bytes = [0u8; 16];
    rand::fill(&mut bytes);
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

/// Generate a 16 hex char span ID (8 random bytes).
pub fn generate_span_id() -> String {
    let mut bytes = [0u8; 8];
    rand::fill(&mut bytes);
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

/// Current time as nanoseconds since Unix epoch.
pub fn now_unix_nano() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64
}

// ── SpanKind ───────────────────────────────────────────────────────────────

/// OTel span kind, matching the OTLP spec values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum SpanKind {
    Unspecified = 0,
    Internal = 1,
    Server = 2,
    Client = 3,
    Producer = 4,
    Consumer = 5,
}

impl SpanKind {
    /// OTLP integer representation.
    pub fn as_u32(&self) -> u32 {
        *self as u32
    }
}

// ── SpanStatus ─────────────────────────────────────────────────────────────

/// OTel span status: 0=unset, 1=ok, 2=error.
#[derive(Debug, Clone)]
pub struct SpanStatus {
    /// Status code: 0=unset, 1=ok, 2=error.
    pub code: u32,
    /// Optional human-readable message (typically set for error status).
    pub message: String,
}

impl SpanStatus {
    pub fn unset() -> Self {
        Self {
            code: 0,
            message: String::new(),
        }
    }

    pub fn ok() -> Self {
        Self {
            code: 1,
            message: String::new(),
        }
    }

    pub fn error(message: &str) -> Self {
        Self {
            code: 2,
            message: message.to_string(),
        }
    }
}

// ── SpanEvent ──────────────────────────────────────────────────────────────

/// An event (annotation/log) attached to a span.
#[derive(Debug, Clone)]
pub struct SpanEvent {
    pub name: String,
    pub timestamp_unix_nano: u64,
    pub attributes: Vec<(String, serde_json::Value)>,
}

impl SpanEvent {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            timestamp_unix_nano: now_unix_nano(),
            attributes: Vec::new(),
        }
    }

    pub fn with_attribute(mut self, key: &str, value: serde_json::Value) -> Self {
        self.attributes.push((key.to_string(), value));
        self
    }
}

// ── OtelSpan ───────────────────────────────────────────────────────────────

/// An OTel-compatible span with trace context, timing, attributes, and events.
#[derive(Debug, Clone)]
pub struct OtelSpan {
    pub trace_id: String,
    pub span_id: String,
    pub parent_span_id: Option<String>,
    pub name: String,
    pub kind: SpanKind,
    pub start_time_unix_nano: u64,
    pub end_time_unix_nano: u64,
    pub attributes: Vec<(String, serde_json::Value)>,
    pub events: Vec<SpanEvent>,
    pub status: SpanStatus,
}

impl OtelSpan {
    /// Create a new span with generated span_id and current start time.
    pub fn new(trace_id: &str, parent_span_id: Option<&str>, name: &str, kind: SpanKind) -> Self {
        Self {
            trace_id: trace_id.to_string(),
            span_id: generate_span_id(),
            parent_span_id: parent_span_id.map(|s| s.to_string()),
            name: name.to_string(),
            kind,
            start_time_unix_nano: now_unix_nano(),
            end_time_unix_nano: 0,
            attributes: Vec::new(),
            events: Vec::new(),
            status: SpanStatus::unset(),
        }
    }

    /// End this span with a status and record the end timestamp.
    pub fn end(&mut self, status: SpanStatus) {
        self.end_time_unix_nano = now_unix_nano();
        self.status = status;
    }

    /// Add an attribute to this span.
    pub fn add_attribute(&mut self, key: &str, value: serde_json::Value) {
        self.attributes.push((key.to_string(), value));
    }

    /// Add an event to this span.
    pub fn add_event(&mut self, event: SpanEvent) {
        self.events.push(event);
    }

    /// Convert attributes to OTLP JSON format:
    /// `[{"key": k, "value": {"stringValue": v}}]` for strings,
    /// `[{"key": k, "value": {"intValue": v}}]` for integers, etc.
    fn attributes_to_otlp(attrs: &[(String, serde_json::Value)]) -> serde_json::Value {
        let arr: Vec<serde_json::Value> = attrs
            .iter()
            .map(|(key, val)| {
                let typed_value = match val {
                    serde_json::Value::String(s) => {
                        serde_json::json!({"stringValue": s})
                    }
                    serde_json::Value::Number(n) => {
                        if let Some(i) = n.as_i64() {
                            serde_json::json!({"intValue": i.to_string()})
                        } else if let Some(f) = n.as_f64() {
                            serde_json::json!({"doubleValue": f})
                        } else {
                            serde_json::json!({"stringValue": n.to_string()})
                        }
                    }
                    serde_json::Value::Bool(b) => {
                        serde_json::json!({"boolValue": b})
                    }
                    _ => {
                        serde_json::json!({"stringValue": val.to_string()})
                    }
                };
                serde_json::json!({"key": key, "value": typed_value})
            })
            .collect();
        serde_json::Value::Array(arr)
    }

    /// Emit this span as OTLP/JSON with lowerCamelCase field names.
    /// Timestamps are strings per OTLP spec.
    pub fn to_otlp_json(&self) -> serde_json::Value {
        let events: Vec<serde_json::Value> = self
            .events
            .iter()
            .map(|e| {
                serde_json::json!({
                    "name": e.name,
                    "timeUnixNano": e.timestamp_unix_nano.to_string(),
                    "attributes": Self::attributes_to_otlp(&e.attributes)
                })
            })
            .collect();

        let mut span = serde_json::json!({
            "traceId": self.trace_id,
            "spanId": self.span_id,
            "name": self.name,
            "kind": self.kind.as_u32(),
            "startTimeUnixNano": self.start_time_unix_nano.to_string(),
            "endTimeUnixNano": self.end_time_unix_nano.to_string(),
            "attributes": Self::attributes_to_otlp(&self.attributes),
            "events": events,
            "status": {
                "code": self.status.code,
                "message": &self.status.message
            }
        });

        if let Some(ref parent) = self.parent_span_id {
            span.as_object_mut()
                .unwrap()
                .insert("parentSpanId".to_string(), serde_json::json!(parent));
        }

        span
    }
}

// ── SpanBuffer ─────────────────────────────────────────────────────────────

/// Buffered collection of OTel spans for batch export.
#[derive(Debug)]
pub struct SpanBuffer {
    spans: Vec<OtelSpan>,
}

impl SpanBuffer {
    pub fn new() -> Self {
        Self { spans: Vec::new() }
    }

    /// Add a completed span to the buffer.
    pub fn push(&mut self, span: OtelSpan) {
        self.spans.push(span);
    }

    /// Take all spans, leaving the buffer empty.
    pub fn drain(&mut self) -> Vec<OtelSpan> {
        std::mem::take(&mut self.spans)
    }

    /// Number of spans in the buffer.
    pub fn len(&self) -> usize {
        self.spans.len()
    }

    /// Whether the buffer is empty.
    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    /// Export all buffered spans as a complete OTLP/JSON envelope.
    ///
    /// Format:
    /// ```json
    /// {"resourceSpans": [{"resource": {"attributes": []},
    ///   "scopeSpans": [{"scope": {"name": "nixe-agent"}, "spans": [...]}]}]}
    /// ```
    pub fn to_otlp_json(&self) -> serde_json::Value {
        let spans: Vec<serde_json::Value> =
            self.spans.iter().map(|s| s.to_otlp_json()).collect();

        serde_json::json!({
            "resourceSpans": [{
                "resource": {
                    "attributes": []
                },
                "scopeSpans": [{
                    "scope": {
                        "name": "nixe-agent"
                    },
                    "spans": spans
                }]
            }]
        })
    }
}

// ── AgentEvent ─────────────────────────────────────────────────────────────

/// An immutable event record for agent state transitions (event sourcing).
#[derive(Debug, Clone)]
pub struct AgentEvent {
    pub agent_id: String,
    pub sequence: u64,
    pub timestamp: String,
    pub event_type: String,
    pub payload: String,
    pub trace_id: Option<String>,
    pub span_id: Option<String>,
}

// ── EventStore ─────────────────────────────────────────────────────────────

/// Schema for the agent_events table.
pub const EVENT_STORE_SCHEMA: &str = "\
CREATE TABLE IF NOT EXISTS agent_events (\
    id INTEGER PRIMARY KEY AUTOINCREMENT, \
    agent_id TEXT NOT NULL, \
    sequence INTEGER NOT NULL, \
    timestamp TEXT NOT NULL DEFAULT (datetime('now')), \
    event_type TEXT NOT NULL, \
    payload TEXT NOT NULL DEFAULT '{}', \
    trace_id TEXT, \
    span_id TEXT\
);\
CREATE INDEX IF NOT EXISTS idx_events_agent ON agent_events(agent_id, sequence);\
CREATE INDEX IF NOT EXISTS idx_events_type ON agent_events(event_type);";

/// Append-only event store backed by SQLite.
///
/// Shares the Brain's SQLite connection via `Rc<RefCell<Connection>>`.
/// Events are never updated or deleted — append-only for audit integrity.
#[derive(Debug)]
pub struct EventStore {
    db: Rc<RefCell<Connection>>,
}

impl EventStore {
    /// Create a new EventStore, executing schema creation on the connection.
    pub fn new(conn: Rc<RefCell<Connection>>) -> Result<Self, String> {
        {
            let db = conn.borrow();
            db.execute_batch(EVENT_STORE_SCHEMA)
                .map_err(|e| format!("failed to create event store schema: {e}"))?;
        }
        Ok(Self { db: conn })
    }

    /// Append an event. Append-only: never UPDATE or DELETE.
    pub fn append(&self, event: &AgentEvent) -> Result<(), String> {
        let db = self.db.borrow();
        db.execute(
            "INSERT INTO agent_events (agent_id, sequence, timestamp, event_type, payload, trace_id, span_id) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![
                event.agent_id,
                event.sequence,
                event.timestamp,
                event.event_type,
                event.payload,
                event.trace_id,
                event.span_id,
            ],
        )
        .map_err(|e| format!("failed to append event: {e}"))?;
        Ok(())
    }

    /// Get the maximum sequence number for an agent (0 if no events exist).
    /// Used for crash recovery sequence initialization.
    pub fn get_max_sequence(&self, agent_id: &str) -> Result<u64, String> {
        let db = self.db.borrow();
        let seq: i64 = db
            .query_row(
                "SELECT COALESCE(MAX(sequence), 0) FROM agent_events WHERE agent_id = ?1",
                rusqlite::params![agent_id],
                |row| row.get(0),
            )
            .map_err(|e| format!("failed to get max sequence: {e}"))?;
        Ok(seq as u64)
    }

    /// Query events for an agent with sequence > since_sequence, ordered ASC.
    pub fn query_events(
        &self,
        agent_id: &str,
        since_sequence: u64,
    ) -> Result<Vec<AgentEvent>, String> {
        let db = self.db.borrow();
        let mut stmt = db
            .prepare(
                "SELECT agent_id, sequence, timestamp, event_type, payload, trace_id, span_id \
                 FROM agent_events WHERE agent_id = ?1 AND sequence > ?2 ORDER BY sequence ASC",
            )
            .map_err(|e| format!("failed to prepare query: {e}"))?;

        let rows = stmt
            .query_map(rusqlite::params![agent_id, since_sequence], |row| {
                Ok(AgentEvent {
                    agent_id: row.get(0)?,
                    sequence: row.get::<_, i64>(1)? as u64,
                    timestamp: row.get(2)?,
                    event_type: row.get(3)?,
                    payload: row.get(4)?,
                    trace_id: row.get(5)?,
                    span_id: row.get(6)?,
                })
            })
            .map_err(|e| format!("failed to query events: {e}"))?;

        let mut events = Vec::new();
        for row in rows {
            events.push(row.map_err(|e| format!("row error: {e}"))?);
        }
        Ok(events)
    }
}

// ── Tests ──────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    // ── ID Generation ──────────────────────────────────────────────────

    #[test]
    fn generate_trace_id_returns_32_hex_chars() {
        let id = generate_trace_id();
        assert_eq!(id.len(), 32, "trace_id length: {}", id.len());
        assert!(
            id.chars().all(|c| c.is_ascii_hexdigit()),
            "trace_id not all hex: {id}"
        );
    }

    #[test]
    fn generate_span_id_returns_16_hex_chars() {
        let id = generate_span_id();
        assert_eq!(id.len(), 16, "span_id length: {}", id.len());
        assert!(
            id.chars().all(|c| c.is_ascii_hexdigit()),
            "span_id not all hex: {id}"
        );
    }

    #[test]
    fn generate_trace_id_unique() {
        let a = generate_trace_id();
        let b = generate_trace_id();
        assert_ne!(a, b, "two trace IDs should differ");
    }

    #[test]
    fn generate_span_id_unique() {
        let a = generate_span_id();
        let b = generate_span_id();
        assert_ne!(a, b, "two span IDs should differ");
    }

    // ── now_unix_nano ──────────────────────────────────────────────────

    #[test]
    fn now_unix_nano_returns_reasonable_value() {
        let ts = now_unix_nano();
        // Should be after 2024-01-01 in nanoseconds
        assert!(
            ts > 1_700_000_000_000_000_000,
            "timestamp too small: {ts}"
        );
    }

    // ── SpanStatus ─────────────────────────────────────────────────────

    #[test]
    fn span_status_code_values() {
        assert_eq!(SpanStatus::unset().code, 0);
        assert_eq!(SpanStatus::ok().code, 1);
        assert_eq!(SpanStatus::error("fail").code, 2);
        assert_eq!(SpanStatus::error("fail").message, "fail");
    }

    // ── SpanKind ───────────────────────────────────────────────────────

    #[test]
    fn span_kind_values() {
        assert_eq!(SpanKind::Unspecified.as_u32(), 0);
        assert_eq!(SpanKind::Internal.as_u32(), 1);
        assert_eq!(SpanKind::Server.as_u32(), 2);
        assert_eq!(SpanKind::Client.as_u32(), 3);
        assert_eq!(SpanKind::Producer.as_u32(), 4);
        assert_eq!(SpanKind::Consumer.as_u32(), 5);
    }

    // ── OtelSpan ───────────────────────────────────────────────────────

    #[test]
    fn otel_span_to_otlp_json_produces_valid_json() {
        let mut span = OtelSpan::new("abc123def456abc123def456abc123de", None, "test-span", SpanKind::Internal);
        span.add_attribute("key1", serde_json::json!("value1"));
        span.add_attribute("key2", serde_json::json!(42));
        span.end(SpanStatus::ok());

        let json = span.to_otlp_json();

        // lowerCamelCase field names
        assert!(json.get("traceId").is_some(), "missing traceId");
        assert!(json.get("spanId").is_some(), "missing spanId");
        assert!(json.get("name").is_some(), "missing name");
        assert!(json.get("kind").is_some(), "missing kind");
        assert!(json.get("startTimeUnixNano").is_some(), "missing startTimeUnixNano");
        assert!(json.get("endTimeUnixNano").is_some(), "missing endTimeUnixNano");
        assert!(json.get("attributes").is_some(), "missing attributes");
        assert!(json.get("events").is_some(), "missing events");
        assert!(json.get("status").is_some(), "missing status");

        // Timestamps as strings per OTLP spec
        assert!(json["startTimeUnixNano"].is_string());
        assert!(json["endTimeUnixNano"].is_string());

        // Attributes in OTLP format
        let attrs = json["attributes"].as_array().unwrap();
        assert_eq!(attrs.len(), 2);
        assert_eq!(attrs[0]["key"], "key1");
        assert!(attrs[0]["value"]["stringValue"].is_string());
        assert_eq!(attrs[1]["key"], "key2");
        // Integer attributes use intValue as string
        assert!(attrs[1]["value"]["intValue"].is_string());

        // No parentSpanId when None
        assert!(json.get("parentSpanId").is_none());
    }

    #[test]
    fn otel_span_with_parent_includes_parent_span_id() {
        let span = OtelSpan::new(
            "abc123def456abc123def456abc123de",
            Some("parent12345678"),
            "child-span",
            SpanKind::Internal,
        );
        let json = span.to_otlp_json();
        assert_eq!(json["parentSpanId"], "parent12345678");
    }

    #[test]
    fn otel_span_with_events() {
        let mut span = OtelSpan::new("aabb", None, "test", SpanKind::Internal);
        let evt = SpanEvent::new("step_started")
            .with_attribute("step", serde_json::json!(1));
        span.add_event(evt);
        span.end(SpanStatus::ok());

        let json = span.to_otlp_json();
        let events = json["events"].as_array().unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["name"], "step_started");
        assert!(events[0]["timeUnixNano"].is_string());
        let attrs = events[0]["attributes"].as_array().unwrap();
        assert_eq!(attrs.len(), 1);
        assert_eq!(attrs[0]["key"], "step");
    }

    #[test]
    fn otel_span_bool_attribute() {
        let mut span = OtelSpan::new("aabb", None, "test", SpanKind::Client);
        span.add_attribute("cache_hit", serde_json::json!(true));
        let json = span.to_otlp_json();
        let attrs = json["attributes"].as_array().unwrap();
        assert_eq!(attrs[0]["value"]["boolValue"], true);
    }

    #[test]
    fn otel_span_float_attribute() {
        let mut span = OtelSpan::new("aabb", None, "test", SpanKind::Client);
        span.add_attribute("cost", serde_json::json!(1.5));
        let json = span.to_otlp_json();
        let attrs = json["attributes"].as_array().unwrap();
        assert!((attrs[0]["value"]["doubleValue"].as_f64().unwrap() - 1.5).abs() < f64::EPSILON);
    }

    // ── SpanBuffer ─────────────────────────────────────────────────────

    #[test]
    fn span_buffer_push_drain_len() {
        let mut buf = SpanBuffer::new();
        assert_eq!(buf.len(), 0);
        assert!(buf.is_empty());

        let span1 = OtelSpan::new("t1", None, "s1", SpanKind::Internal);
        let span2 = OtelSpan::new("t1", None, "s2", SpanKind::Internal);
        buf.push(span1);
        buf.push(span2);
        assert_eq!(buf.len(), 2);
        assert!(!buf.is_empty());

        let drained = buf.drain();
        assert_eq!(drained.len(), 2);
        assert_eq!(buf.len(), 0);
        assert!(buf.is_empty());
    }

    #[test]
    fn span_buffer_to_otlp_json_envelope() {
        let mut buf = SpanBuffer::new();
        let mut span = OtelSpan::new("t1", None, "test", SpanKind::Internal);
        span.end(SpanStatus::ok());
        buf.push(span);

        let json = buf.to_otlp_json();

        // Check envelope structure
        let resource_spans = json["resourceSpans"].as_array().unwrap();
        assert_eq!(resource_spans.len(), 1);

        let resource = &resource_spans[0]["resource"];
        assert!(resource["attributes"].is_array());

        let scope_spans = resource_spans[0]["scopeSpans"].as_array().unwrap();
        assert_eq!(scope_spans.len(), 1);
        assert_eq!(scope_spans[0]["scope"]["name"], "nixe-agent");

        let spans = scope_spans[0]["spans"].as_array().unwrap();
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0]["name"], "test");
    }

    // ── EventStore ─────────────────────────────────────────────────────

    fn make_event_store() -> EventStore {
        let conn = Connection::open_in_memory().unwrap();
        let shared = Rc::new(RefCell::new(conn));
        EventStore::new(shared).unwrap()
    }

    fn make_event(agent_id: &str, seq: u64, event_type: &str) -> AgentEvent {
        AgentEvent {
            agent_id: agent_id.to_string(),
            sequence: seq,
            timestamp: "2026-03-04T12:00:00Z".to_string(),
            event_type: event_type.to_string(),
            payload: "{}".to_string(),
            trace_id: None,
            span_id: None,
        }
    }

    #[test]
    fn event_store_new_creates_table() {
        let store = make_event_store();
        // Verify table exists by querying it
        let result = store.get_max_sequence("nonexistent");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 0);
    }

    #[test]
    fn event_store_append_inserts_event() {
        let store = make_event_store();
        let event = make_event("agent1", 1, "step_started");
        let result = store.append(&event);
        assert!(result.is_ok());

        let max = store.get_max_sequence("agent1").unwrap();
        assert_eq!(max, 1);
    }

    #[test]
    fn event_store_get_max_sequence_empty() {
        let store = make_event_store();
        assert_eq!(store.get_max_sequence("nobody").unwrap(), 0);
    }

    #[test]
    fn event_store_get_max_sequence_after_inserts() {
        let store = make_event_store();
        store.append(&make_event("a1", 1, "start")).unwrap();
        store.append(&make_event("a1", 2, "step")).unwrap();
        store.append(&make_event("a1", 5, "end")).unwrap();
        assert_eq!(store.get_max_sequence("a1").unwrap(), 5);
    }

    #[test]
    fn event_store_query_events_returns_in_order() {
        let store = make_event_store();
        store.append(&make_event("a1", 1, "start")).unwrap();
        store.append(&make_event("a1", 3, "step")).unwrap();
        store.append(&make_event("a1", 2, "step")).unwrap();

        let events = store.query_events("a1", 0).unwrap();
        assert_eq!(events.len(), 3);
        assert_eq!(events[0].sequence, 1);
        assert_eq!(events[1].sequence, 2);
        assert_eq!(events[2].sequence, 3);
    }

    #[test]
    fn event_store_query_events_since_sequence() {
        let store = make_event_store();
        store.append(&make_event("a1", 1, "start")).unwrap();
        store.append(&make_event("a1", 2, "step")).unwrap();
        store.append(&make_event("a1", 3, "end")).unwrap();

        let events = store.query_events("a1", 1).unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].sequence, 2);
        assert_eq!(events[1].sequence, 3);
    }

    #[test]
    fn event_store_append_only_persists() {
        let store = make_event_store();
        store.append(&make_event("a1", 1, "first")).unwrap();
        store.append(&make_event("a1", 2, "second")).unwrap();
        store.append(&make_event("a1", 3, "third")).unwrap();

        // All three should be there
        let events = store.query_events("a1", 0).unwrap();
        assert_eq!(events.len(), 3);
        assert_eq!(events[0].event_type, "first");
        assert_eq!(events[1].event_type, "second");
        assert_eq!(events[2].event_type, "third");
    }

    #[test]
    fn event_store_multiple_agents_isolated() {
        let store = make_event_store();
        store.append(&make_event("a1", 1, "start")).unwrap();
        store.append(&make_event("a2", 1, "start")).unwrap();
        store.append(&make_event("a1", 2, "end")).unwrap();

        let a1_events = store.query_events("a1", 0).unwrap();
        assert_eq!(a1_events.len(), 2);
        let a2_events = store.query_events("a2", 0).unwrap();
        assert_eq!(a2_events.len(), 1);

        assert_eq!(store.get_max_sequence("a1").unwrap(), 2);
        assert_eq!(store.get_max_sequence("a2").unwrap(), 1);
    }

    #[test]
    fn agent_event_with_trace_context_roundtrips() {
        let store = make_event_store();
        let event = AgentEvent {
            agent_id: "a1".to_string(),
            sequence: 1,
            timestamp: "2026-03-04T12:00:00Z".to_string(),
            event_type: "step_started".to_string(),
            payload: r#"{"step":1}"#.to_string(),
            trace_id: Some("aabbccdd11223344aabbccdd11223344".to_string()),
            span_id: Some("1122334455667788".to_string()),
        };
        store.append(&event).unwrap();

        let events = store.query_events("a1", 0).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(
            events[0].trace_id.as_deref(),
            Some("aabbccdd11223344aabbccdd11223344")
        );
        assert_eq!(events[0].span_id.as_deref(), Some("1122334455667788"));
        assert_eq!(events[0].payload, r#"{"step":1}"#);
    }

    #[test]
    fn event_store_shared_connection() {
        // Verify EventStore can share a connection (Rc<RefCell<Connection>>)
        let conn = Connection::open_in_memory().unwrap();
        let shared = Rc::new(RefCell::new(conn));
        let store1 = EventStore::new(Rc::clone(&shared)).unwrap();
        // Second store on same connection should work (idempotent schema)
        let store2 = EventStore::new(Rc::clone(&shared)).unwrap();

        store1.append(&make_event("a1", 1, "from_store1")).unwrap();
        // store2 should see it
        let events = store2.query_events("a1", 0).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].event_type, "from_store1");
    }
}
