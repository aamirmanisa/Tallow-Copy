//! Integration test for GET /api/v1/honesty-audit.json.
//!
//! In dev mode (no `DATABASE_URL`) the route gracefully returns an empty
//! rolling window but must still produce a valid SHA-256 hash and the
//! stable envelope fields (`window_days = 7`, `records` array).

use std::sync::Arc;

use axum::body::{to_bytes, Body};
use axum::http::Request;
use hackthecart_api::{build_router, state::AppState};
use tower::ServiceExt;

#[tokio::test]
async fn test_honesty_audit_has_hash_and_records() {
    let state = Arc::new(AppState::new().await.unwrap());
    let app = build_router(state);

    let req = Request::builder()
        .uri("/api/v1/honesty-audit.json")
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), 200);

    let body = to_bytes(resp.into_body(), 1 << 20).await.unwrap();
    let v: serde_json::Value = serde_json::from_slice(&body).unwrap();

    assert!(v["sha256"].is_string(), "sha256 must be a string");
    assert_eq!(
        v["sha256"].as_str().unwrap().len(),
        64,
        "sha256 must be 64 hex chars"
    );
    assert_eq!(v["window_days"].as_i64(), Some(7));
    assert!(v["records"].is_array(), "records must be an array");
    assert!(v["generated_at"].is_string());
    assert!(v["total_observations"].is_i64());
    assert!(v["distinct_skus"].is_i64());
}
