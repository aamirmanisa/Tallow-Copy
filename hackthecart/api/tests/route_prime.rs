//! Integration test for POST /api/v1/prime/:id (W3-T8).

use axum::body::Body;
use axum::http::Request;
use tower::ServiceExt;

#[tokio::test]
async fn test_prime_returns_200_or_202() {
    let app = hackthecart_api::test_app().await;
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/prime/eg-test-1")
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();
    assert!(
        resp.status() == 200 || resp.status() == 202,
        "expected 200 or 202, got {}",
        resp.status()
    );
    let body = axum::body::to_bytes(resp.into_body(), 1 << 20)
        .await
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(v["equivalence_group_id"], "eg-test-1");
    assert!(v["status"].is_string());
    assert!(v["priming_in_background"].is_boolean());
    assert!(v["wait_budget_ms"].is_number());
}
