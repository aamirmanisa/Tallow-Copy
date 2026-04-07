use std::sync::Arc;

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use hackthecart_api::{build_router, state::AppState};
use tower::ServiceExt;

async fn app() -> axum::Router {
    let state = Arc::new(AppState::new().await.unwrap());
    build_router(state)
}

async fn body_string(body: Body) -> String {
    let bytes = to_bytes(body, 1024 * 1024).await.unwrap();
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[tokio::test]
async fn health_ok() {
    let app = app().await;
    let resp = app
        .oneshot(Request::builder().uri("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_string(resp.into_body()).await, "ok");
}

#[tokio::test]
async fn ready_ok() {
    let app = app().await;
    let resp = app
        .oneshot(Request::builder().uri("/ready").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn get_product_found() {
    let app = app().await;
    let resp = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/products/abc")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_string(resp.into_body()).await;
    assert!(body.contains("abc"));
}

#[tokio::test]
async fn get_product_not_found() {
    let app = app().await;
    let resp = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/products/missing")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn search_requires_q() {
    let app = app().await;
    let resp = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/products/search?q=")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn search_ok() {
    let app = app().await;
    let resp = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/products/search?q=milk&zip=77406&limit=5")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn current_prices_ok() {
    let app = app().await;
    let resp = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/products/abc/prices?zip=77406")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn history_ok() {
    let app = app().await;
    let resp = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/products/abc/history?days=30")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn history_bad_days() {
    let app = app().await;
    let resp = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/products/abc/history?days=0")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn basket_optimize_ok() {
    let app = app().await;
    let body = serde_json::json!({
        "name": "pancakes",
        "zip": "77406",
        "ingredients": [{"name":"flour","quantity":2.0,"unit":"cup"}]
    })
    .to_string();
    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/basket/optimize")
                .header("content-type", "application/json")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn basket_empty_rejected() {
    let app = app().await;
    let body = serde_json::json!({"name":"x","zip":"1","ingredients":[]}).to_string();
    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/basket/optimize")
                .header("content-type", "application/json")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn stores_near_ok() {
    let app = app().await;
    let resp = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/stores/near/77406?radius=10")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}
