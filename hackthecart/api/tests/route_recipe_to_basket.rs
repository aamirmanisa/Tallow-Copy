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
async fn test_recipe_to_basket_400_on_bad_url() {
    let app = app().await;
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/recipe-to-basket")
        .header("content-type", "application/json")
        .body(Body::from(r#"{"url":"not-a-url"}"#))
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_recipe_to_basket_accepts_http_url() {
    let app = app().await;
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/recipe-to-basket")
        .header("content-type", "application/json")
        .body(Body::from(
            r#"{"url":"https://example.com/recipes/pasta","zip":"77001"}"#,
        ))
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
    let body = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(body.contains("recipe_url"));
    assert!(body.contains("cheapest_total_cents"));
}
