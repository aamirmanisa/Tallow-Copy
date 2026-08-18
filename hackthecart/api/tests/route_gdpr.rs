use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::{to_bytes, Body};
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use hackthecart_api::{build_router, state::AppState};
use tower::ServiceExt;
use uuid::Uuid;

#[derive(Clone)]
struct TestFixture {
    app: axum::Router,
    token: String,
}

async fn fixture() -> TestFixture {
    std::env::set_var("HACKTHECART_DISABLE_METRICS", "1");
    std::env::set_var("HACKTHECART_DISABLE_RATE_LIMIT", "1");
    let state = Arc::new(AppState::new().await.expect("app state"));
    let (token, _) = state.sessions.create(Uuid::new_v4(), None, None).await;
    TestFixture {
        app: build_router(state),
        token,
    }
}

async fn json_body(resp: axum::response::Response) -> serde_json::Value {
    let bytes = to_bytes(resp.into_body(), 1 << 20).await.unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn gdpr_export_requires_auth() {
    let fixture = fixture().await;
    let resp = fixture
        .app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/account/export")
                .header("x-forwarded-for", "127.0.0.1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn gdpr_export_ok() {
    let fixture = fixture().await;
    let resp = fixture
        .app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/account/export")
                .header("authorization", format!("Bearer {}", fixture.token))
                .header("x-forwarded-for", "127.0.0.1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::OK);
    let v = json_body(resp).await;
    assert_eq!(v["status"], "pending");
    assert_eq!(v["eta_days"], 30);
    assert!(v["request_id"].as_str().is_some());
}

#[tokio::test]
async fn gdpr_delete_ok() {
    let fixture = fixture().await;
    let resp = fixture
        .app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/account/delete")
                .header("authorization", format!("Bearer {}", fixture.token))
                .header("x-forwarded-for", "127.0.0.1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::OK);
    let v = json_body(resp).await;
    assert_eq!(v["status"], "processing");
    assert_eq!(v["eta_days"], 30);
    assert!(v["request_id"].as_str().is_some());
}

#[tokio::test]
async fn gdpr_rectify_allowed_ok() {
    let fixture = fixture().await;
    let body = serde_json::json!({
        "field": "display_name",
        "new_value": "Test User"
    })
    .to_string();

    let resp = fixture
        .app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/account/rectify")
                .header("authorization", format!("Bearer {}", fixture.token))
                .header("x-forwarded-for", "127.0.0.1")
                .header("content-type", "application/json")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::OK);
    let v = json_body(resp).await;
    assert_eq!(v["status"], "completed");
}

#[tokio::test]
async fn gdpr_rectify_disallowed_rejected() {
    let fixture = fixture().await;
    let body = serde_json::json!({
        "field": "role",
        "new_value": "admin"
    })
    .to_string();

    let resp = fixture
        .app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/account/rectify")
                .header("authorization", format!("Bearer {}", fixture.token))
                .header("x-forwarded-for", "127.0.0.1")
                .header("content-type", "application/json")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn gdpr_consent_allows_anonymous() {
    let fixture = fixture().await;
    let body = serde_json::json!({
        "consent_type": "cookies",
        "consent_version": "v1-2026-04",
        "granted": true,
        "user_agent": "integration-test"
    })
    .to_string();

    let mut req = Request::builder()
        .method("POST")
        .uri("/api/v1/consent")
        .header("x-forwarded-for", "127.0.0.1")
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap();
    req.extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 8080))));

    let resp = fixture.app.oneshot(req).await.unwrap();

    assert_eq!(resp.status(), StatusCode::OK);
    let v = json_body(resp).await;
    assert_eq!(v["recorded"], true);
    assert!(v["consent_id"].as_str().is_some());
    assert_eq!(v["effective_granted"], true);
}

#[tokio::test]
async fn gdpr_consent_honors_gpc_signal() {
    let fixture = fixture().await;
    let body = serde_json::json!({
        "consent_type": "analytics",
        "consent_version": "v1-2026-04",
        "granted": true,
        "user_agent": "integration-test"
    })
    .to_string();

    let mut req = Request::builder()
        .method("POST")
        .uri("/api/v1/consent")
        .header("x-forwarded-for", "127.0.0.1")
        .header("sec-gpc", "1")
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap();
    req.extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 8080))));

    let resp = fixture.app.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let v = json_body(resp).await;
    assert_eq!(v["recorded"], true);
    assert_eq!(v["effective_granted"], false);
}
