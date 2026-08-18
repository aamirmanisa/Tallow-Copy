use axum::body::{to_bytes, Body};
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::net::SocketAddr;
use tower::ServiceExt;

type HmacSha256 = Hmac<Sha256>;

fn stripe_signature(secret: &str, payload: &str, ts: i64) -> String {
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).expect("hmac key");
    let signed = format!("{ts}.{payload}");
    mac.update(signed.as_bytes());
    let sig_hex = hex::encode(mac.finalize().into_bytes());
    format!("t={ts},v1={sig_hex}")
}

#[tokio::test]
async fn subscription_deleted_webhook_is_accepted_with_valid_signature() {
    std::env::set_var("STRIPE_WEBHOOK_SECRET", "whsec_test");
    std::env::set_var(
        "DATABASE_URL",
        "postgres://invalid:invalid@127.0.0.1:1/hackthecart",
    );
    let app = hackthecart_api::test_app().await;

    let payload = serde_json::json!({
        "id": "evt_test_subscription_deleted",
        "type": "customer.subscription.deleted",
        "data": {
            "object": {
                "id": "sub_test_123"
            }
        }
    })
    .to_string();

    let now = chrono::Utc::now().timestamp();
    let signature = stripe_signature("whsec_test", &payload, now);

    let mut req = Request::builder()
        .method("POST")
        .uri("/api/v1/billing/webhook")
        .header("content-type", "application/json")
        .header("stripe-signature", signature)
        .body(Body::from(payload))
        .unwrap();
    req.extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 50001))));
    let resp = app.oneshot(req).await.unwrap();
    let status = resp.status();
    let body = to_bytes(resp.into_body(), 1 << 20).await.unwrap();
    let body_s = String::from_utf8_lossy(&body);
    assert_eq!(status, StatusCode::OK, "unexpected body: {body_s}");
}

#[tokio::test]
async fn webhook_rejects_stale_timestamp() {
    std::env::set_var("STRIPE_WEBHOOK_SECRET", "whsec_test");
    std::env::set_var(
        "DATABASE_URL",
        "postgres://invalid:invalid@127.0.0.1:1/hackthecart",
    );
    let app = hackthecart_api::test_app().await;

    let payload = serde_json::json!({
        "id": "evt_test_stale",
        "type": "customer.subscription.deleted",
        "data": {
            "object": {
                "id": "sub_test_stale"
            }
        }
    })
    .to_string();

    let stale = chrono::Utc::now().timestamp() - 3600;
    let signature = stripe_signature("whsec_test", &payload, stale);

    let mut req = Request::builder()
        .method("POST")
        .uri("/api/v1/billing/webhook")
        .header("content-type", "application/json")
        .header("stripe-signature", signature)
        .body(Body::from(payload))
        .unwrap();
    req.extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 50002))));
    let resp = app.oneshot(req).await.unwrap();
    let status = resp.status();
    let body = to_bytes(resp.into_body(), 1 << 20).await.unwrap();
    let body_s = String::from_utf8_lossy(&body);
    assert_eq!(status, StatusCode::BAD_REQUEST, "unexpected body: {body_s}");
}
