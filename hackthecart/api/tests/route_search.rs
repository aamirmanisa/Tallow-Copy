use std::sync::Arc;

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use hackthecart_api::{build_router, state::AppState};
use tower::ServiceExt;

async fn app() -> axum::Router {
    let state = Arc::new(AppState::new().await.unwrap());
    build_router(state)
}

#[tokio::test]
async fn test_search_returns_200_with_query() {
    let app = app().await;
    let req = Request::builder()
        .uri("/api/v1/search?q=eggs&zip=77001&limit=5")
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = to_bytes(resp.into_body(), 1 << 20).await.unwrap();
    let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(v["groups"].is_array());
    assert!(v["query"].is_string());
    assert_eq!(v["query"], "eggs");
}

#[tokio::test]
async fn test_search_400_on_missing_q() {
    let app = app().await;
    let req = Request::builder()
        .uri("/api/v1/search")
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}
