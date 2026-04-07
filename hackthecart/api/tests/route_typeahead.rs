//! Integration test for GET /api/v1/search/typeahead (W3-T5).

use axum::body::Body;
use axum::http::Request;
use tower::ServiceExt;

#[tokio::test]
async fn test_typeahead_returns_cards() {
    let app = hackthecart_api::test_app().await;
    let req = Request::builder()
        .uri("/api/v1/search/typeahead?q=ch")
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), 200);
    let body = axum::body::to_bytes(resp.into_body(), 1 << 20)
        .await
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(v["categories"].is_array());
    assert!(v["recipes"].is_array());
    assert!(v["suggested_searches"].is_array());
    assert_eq!(v["query"], "ch");
}

#[tokio::test]
async fn test_typeahead_rejects_empty_query() {
    let app = hackthecart_api::test_app().await;
    let req = Request::builder()
        .uri("/api/v1/search/typeahead?q=")
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), 400);
}
