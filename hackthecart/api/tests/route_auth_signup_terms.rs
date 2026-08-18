use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use tower::ServiceExt;

async fn json_body(resp: axum::response::Response) -> serde_json::Value {
    let bytes = to_bytes(resp.into_body(), 1 << 20).await.unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn magic_link_request_rejects_without_terms() {
    let app = hackthecart_api::test_app().await;
    let body = serde_json::json!({
        "email": "terms-test@example.com"
    })
    .to_string();

    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/auth/magic-link/request")
                .header("content-type", "application/json")
                .header("x-forwarded-for", "127.0.0.1")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn magic_link_request_accepts_with_terms() {
    let app = hackthecart_api::test_app().await;
    let body = serde_json::json!({
        "email": "terms-test@example.com",
        "terms_accepted": true
    })
    .to_string();

    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/auth/magic-link/request")
                .header("content-type", "application/json")
                .header("x-forwarded-for", "127.0.0.1")
                .header("user-agent", "integration-test")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::OK);
    let v = json_body(resp).await;
    assert_eq!(v["sent"], true);
}

#[tokio::test]
async fn passkey_register_start_rejects_without_terms() {
    let app = hackthecart_api::test_app().await;
    let body = serde_json::json!({
        "username": "tester"
    })
    .to_string();

    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/auth/passkey/register/start")
                .header("content-type", "application/json")
                .header("x-forwarded-for", "127.0.0.1")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn passkey_register_start_accepts_with_terms() {
    let app = hackthecart_api::test_app().await;
    let body = serde_json::json!({
        "username": "tester",
        "terms_accepted": true
    })
    .to_string();

    let resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/auth/passkey/register/start")
                .header("content-type", "application/json")
                .header("x-forwarded-for", "127.0.0.1")
                .header("user-agent", "integration-test")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::OK);
    let v = json_body(resp).await;
    assert!(v["challenge_id"].as_str().is_some());
    assert!(v["user_id"].as_str().is_some());
}
