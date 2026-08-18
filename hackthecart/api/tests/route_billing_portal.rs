use std::sync::Arc;

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use serde_json::json;
use tower::ServiceExt;
use uuid::Uuid;

async fn mock_create_customer() -> Json<serde_json::Value> {
    Json(json!({
        "id": "cus_test_123"
    }))
}

async fn mock_create_portal() -> Json<serde_json::Value> {
    Json(json!({
        "url": "https://billing.stripe.test/session/cancel"
    }))
}

async fn launch_mock_stripe() -> String {
    let app = Router::new()
        .route("/v1/customers", post(mock_create_customer))
        .route("/v1/billing_portal/sessions", post(mock_create_portal));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock stripe listener");
    let addr = listener.local_addr().expect("mock stripe local addr");
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve mock stripe");
    });
    format!("http://{}", addr)
}

#[tokio::test]
async fn billing_portal_flow_returns_portal_url() {
    let mock_base = launch_mock_stripe().await;

    std::env::set_var("STRIPE_SECRET_KEY", "sk_test_dummy");
    std::env::set_var("STRIPE_API_BASE_URL", &mock_base);
    std::env::set_var("HACKTHECART_DISABLE_METRICS", "1");
    std::env::set_var("HACKTHECART_DISABLE_RATE_LIMIT", "1");
    std::env::set_var(
        "DATABASE_URL",
        "postgres://invalid:invalid@127.0.0.1:1/hackthecart",
    );

    let state = Arc::new(
        hackthecart_api::state::AppState::new()
            .await
            .expect("app state"),
    );
    let app = hackthecart_api::build_router(state.clone());
    let (token, _) = state.sessions.create(Uuid::new_v4(), None, None).await;

    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/billing/portal")
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::OK);
    let body = to_bytes(resp.into_body(), 1 << 20)
        .await
        .expect("body bytes");
    let payload: serde_json::Value = serde_json::from_slice(&body).expect("json body");
    assert_eq!(
        payload["portal_url"].as_str(),
        Some("https://billing.stripe.test/session/cancel")
    );
}
