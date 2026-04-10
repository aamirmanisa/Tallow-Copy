//! Stripe Checkout / Customer Portal / webhook routes.
//!
//! Uses hand-rolled reqwest calls against the Stripe API (no async-stripe dep).
//! Reads `STRIPE_SECRET_KEY` and `STRIPE_WEBHOOK_SECRET` from env.
//! Webhook signature verification is implemented with HMAC-SHA256 + replay protection.

use std::sync::Arc;

use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::post,
    Json, Router,
};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use subtle::ConstantTimeEq;

use crate::error::{ApiError, ApiResult};
use crate::middleware::auth::AuthUser;

type HmacSha256 = Hmac<Sha256>;

/// Verify a Stripe webhook signature header against the raw payload.
///
/// Header format: `t=<unix-ts>,v1=<hex-sig>[,v1=<hex-sig>...]`
/// Signed payload: `"<timestamp>.<payload>"`, HMAC-SHA256 keyed by `secret`.
/// Rejects timestamps older than 5 minutes (replay protection).
fn verify_stripe_signature(
    payload: &[u8],
    signature_header: &str,
    secret: &str,
) -> Result<(), ApiError> {
    let mut timestamp: Option<i64> = None;
    let mut sigs: Vec<Vec<u8>> = Vec::new();

    for part in signature_header.split(',') {
        let (k, v) = part
            .split_once('=')
            .ok_or_else(|| ApiError::BadRequest("malformed stripe signature".into()))?;
        match k {
            "t" => {
                timestamp = Some(
                    v.parse::<i64>()
                        .map_err(|_| ApiError::BadRequest("bad stripe timestamp".into()))?,
                );
            }
            "v1" => {
                let bytes = hex_decode(v)
                    .ok_or_else(|| ApiError::BadRequest("bad stripe v1 hex".into()))?;
                sigs.push(bytes);
            }
            _ => {}
        }
    }

    let ts = timestamp.ok_or_else(|| ApiError::BadRequest("missing t= in signature".into()))?;
    let now = chrono::Utc::now().timestamp();
    if (now - ts).abs() > 300 {
        return Err(ApiError::BadRequest("stripe webhook timestamp outside tolerance".into()));
    }

    let mut signed_payload = Vec::with_capacity(payload.len() + 16);
    signed_payload.extend_from_slice(ts.to_string().as_bytes());
    signed_payload.push(b'.');
    signed_payload.extend_from_slice(payload);

    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|_| ApiError::BadRequest("bad webhook secret".into()))?;
    mac.update(&signed_payload);
    let expected = mac.finalize().into_bytes();

    for sig in &sigs {
        if sig.len() == expected.len() && bool::from(sig.ct_eq(expected.as_slice())) {
            return Ok(());
        }
    }
    Err(ApiError::Unauthorized)
}

fn hex_decode(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(s.len() / 2);
    let bytes = s.as_bytes();
    for i in (0..bytes.len()).step_by(2) {
        let hi = (bytes[i] as char).to_digit(16)?;
        let lo = (bytes[i + 1] as char).to_digit(16)?;
        out.push((hi * 16 + lo) as u8);
    }
    Some(out)
}
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/checkout", post(create_checkout))
        .route("/portal", post(create_portal))
        .route("/webhook", post(stripe_webhook))
}

#[derive(Debug, Deserialize)]
pub struct CheckoutRequest {
    /// One of: pro_monthly, pro_annual, family_monthly, family_annual, ultra
    pub plan: String,
    pub success_url: Option<String>,
    pub cancel_url: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CheckoutResponse {
    pub session_id: String,
    pub session_url: String,
}

#[derive(Debug, Serialize)]
pub struct PortalResponse {
    pub portal_url: String,
}

/// Maps a plan slug to the env var holding its Stripe price id.
const PLAN_PRICE_ENV: &[(&str, &str)] = &[
    ("pro_monthly", "STRIPE_PRICE_PRO_MONTHLY"),
    ("pro_annual", "STRIPE_PRICE_PRO_ANNUAL"),
    ("family_monthly", "STRIPE_PRICE_FAMILY_MONTHLY"),
    ("family_annual", "STRIPE_PRICE_FAMILY_ANNUAL"),
    ("ultra", "STRIPE_PRICE_ULTRA"),
];

async fn get_or_create_stripe_customer(
    state: &AppState,
    user_id: uuid::Uuid,
    stripe_key: &str,
) -> Result<String, ApiError> {
    if let Some(existing) = state
        .gdpr
        .get_stripe_customer_id(user_id)
        .await
        .map_err(ApiError::Internal)?
    {
        return Ok(existing);
    }

    let client = reqwest::Client::new();
    let user_id_str = user_id.to_string();
    let form = [
        ("metadata[user_id]", user_id_str.as_str()),
    ];

    let resp: serde_json::Value = client
        .post("https://api.stripe.com/v1/customers")
        .basic_auth(stripe_key, Some(""))
        .form(&form)
        .send()
        .await
        .map_err(|e| ApiError::Internal(e.into()))?
        .json()
        .await
        .map_err(|e| ApiError::Internal(e.into()))?;

    let customer_id = resp["id"]
        .as_str()
        .ok_or_else(|| ApiError::Internal(anyhow::anyhow!("stripe: no customer id in response")))?
        .to_string();

    state
        .gdpr
        .set_stripe_customer_id(user_id, &customer_id)
        .await
        .map_err(ApiError::Internal)?;

    Ok(customer_id)
}

/// Create a Stripe Checkout session for the authenticated user.
pub async fn create_checkout(
    auth_user: AuthUser,
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CheckoutRequest>,
) -> ApiResult<Json<CheckoutResponse>> {
    let price_env = PLAN_PRICE_ENV
        .iter()
        .find(|(p, _)| *p == payload.plan.as_str())
        .ok_or_else(|| ApiError::BadRequest(format!("unknown plan: {}", payload.plan)))?
        .1;

    let price_id = std::env::var(price_env).map_err(|_| {
        ApiError::Internal(anyhow::anyhow!(
            "stripe price not configured: {price_env}"
        ))
    })?;
    let stripe_key = std::env::var("STRIPE_SECRET_KEY")
        .map_err(|_| ApiError::Internal(anyhow::anyhow!("stripe not configured")))?;

    let customer_id = get_or_create_stripe_customer(&state, auth_user.0, &stripe_key).await?;

    let success_url = payload
        .success_url
        .unwrap_or_else(|| "https://hackthecart.app/account?success=true".into());
    let cancel_url = payload
        .cancel_url
        .unwrap_or_else(|| "https://hackthecart.app/pricing?canceled=true".into());

    let client = reqwest::Client::new();
    let form = [
        ("mode", "subscription"),
        ("customer", customer_id.as_str()),
        ("line_items[0][price]", price_id.as_str()),
        ("line_items[0][quantity]", "1"),
        ("success_url", success_url.as_str()),
        ("cancel_url", cancel_url.as_str()),
        ("allow_promotion_codes", "true"),
        ("client_reference_id", ""),
    ];

    let resp: serde_json::Value = client
        .post("https://api.stripe.com/v1/checkout/sessions")
        .basic_auth(&stripe_key, Some(""))
        .form(&form)
        .send()
        .await
        .map_err(|e| ApiError::Internal(e.into()))?
        .json()
        .await
        .map_err(|e| ApiError::Internal(e.into()))?;

    let session_id = resp["id"]
        .as_str()
        .ok_or_else(|| ApiError::Internal(anyhow::anyhow!("stripe: no session id")))?
        .to_string();
    let session_url = resp["url"]
        .as_str()
        .ok_or_else(|| ApiError::Internal(anyhow::anyhow!("stripe: no checkout url")))?
        .to_string();

    Ok(Json(CheckoutResponse {
        session_id,
        session_url,
    }))
}

/// Open the Stripe Customer Portal so the user can self-serve their subscription.
pub async fn create_portal(
    auth_user: AuthUser,
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<PortalResponse>> {
    let stripe_key = std::env::var("STRIPE_SECRET_KEY")
        .map_err(|_| ApiError::Internal(anyhow::anyhow!("stripe not configured")))?;

    let customer_id = get_or_create_stripe_customer(&state, auth_user.0, &stripe_key).await?;

    let client = reqwest::Client::new();
    let form = [
        ("customer", customer_id.as_str()),
        ("return_url", "https://hackthecart.app/account"),
    ];

    let resp: serde_json::Value = client
        .post("https://api.stripe.com/v1/billing_portal/sessions")
        .basic_auth(&stripe_key, Some(""))
        .form(&form)
        .send()
        .await
        .map_err(|e| ApiError::Internal(e.into()))?
        .json()
        .await
        .map_err(|e| ApiError::Internal(e.into()))?;

    let portal_url = resp["url"]
        .as_str()
        .ok_or_else(|| ApiError::Internal(anyhow::anyhow!("stripe: no portal url")))?
        .to_string();

    Ok(Json(PortalResponse { portal_url }))
}

/// Stripe webhook handler. Verifies the signature, deduplicates by event id,
/// and applies subscription state changes idempotently.
pub async fn stripe_webhook(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<StatusCode> {
    let signature = headers
        .get("stripe-signature")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| ApiError::BadRequest("missing stripe-signature".into()))?;

    let secret = std::env::var("STRIPE_WEBHOOK_SECRET")
        .map_err(|_| ApiError::Unauthorized)?;
    verify_stripe_signature(&body, signature, &secret)?;

    // Parse the full event so we can dedupe + dispatch + persist.
    let event: serde_json::Value = serde_json::from_slice(&body)
        .map_err(|e| ApiError::BadRequest(format!("invalid event payload: {e}")))?;

    let event_id = event["id"]
        .as_str()
        .ok_or_else(|| ApiError::BadRequest("missing event id".into()))?
        .to_string();
    let event_type = event["type"]
        .as_str()
        .ok_or_else(|| ApiError::BadRequest("missing event type".into()))?
        .to_string();

    let pool = match state.pool.as_ref() {
        Some(p) => p,
        None => {
            // No DB configured — log and accept so Stripe doesn't retry forever.
            tracing::warn!(
                event_id = %event_id,
                event_type = %event_type,
                "stripe webhook received but no DB pool configured; skipping persistence"
            );
            return Ok(StatusCode::OK);
        }
    };

    // Idempotency: insert the event row; if it already exists, skip processing.
    let now_secs = chrono::Utc::now().timestamp();
    let inserted = sqlx::query(
        "INSERT INTO stripe_events (id, type, received_at, payload, processed) \
         VALUES ($1, $2, $3, $4, FALSE) ON CONFLICT (id) DO NOTHING",
    )
    .bind(&event_id)
    .bind(&event_type)
    .bind(now_secs)
    .bind(&event)
    .execute(pool)
    .await
    .map_err(|e| ApiError::Internal(e.into()))?;

    if inserted.rows_affected() == 0 {
        tracing::info!(event_id = %event_id, "stripe event already processed, skipping");
        return Ok(StatusCode::OK);
    }

    // Handle the event type.
    let handle_result: Result<(), sqlx::Error> = async {
        match event_type.as_str() {
            "checkout.session.completed" => {
                let customer_id = event["data"]["object"]["customer"].as_str().unwrap_or("");
                let subscription_id =
                    event["data"]["object"]["subscription"].as_str().unwrap_or("");

                sqlx::query(
                    r#"UPDATE users SET
                       stripe_customer_id = $1,
                       stripe_subscription_id = $2,
                       subscription_status = 'active',
                       subscription_updated_at = NOW()
                       WHERE stripe_customer_id = $1"#,
                )
                .bind(customer_id)
                .bind(subscription_id)
                .execute(pool)
                .await?;

                tracing::info!(event_id = %event_id, customer = %customer_id, "checkout.session.completed");
            }
            "customer.subscription.updated" => {
                let subscription_id = event["data"]["object"]["id"].as_str().unwrap_or("");
                let status = event["data"]["object"]["status"]
                    .as_str()
                    .unwrap_or("unknown");

                sqlx::query(
                    "UPDATE users SET subscription_status = $1, subscription_updated_at = NOW() \
                     WHERE stripe_subscription_id = $2",
                )
                .bind(status)
                .bind(subscription_id)
                .execute(pool)
                .await?;

                tracing::info!(event_id = %event_id, status = %status, "subscription updated");
            }
            "customer.subscription.deleted" => {
                let subscription_id = event["data"]["object"]["id"].as_str().unwrap_or("");
                sqlx::query(
                    "UPDATE users SET subscription_status = 'canceled', \
                     subscription_updated_at = NOW() WHERE stripe_subscription_id = $1",
                )
                .bind(subscription_id)
                .execute(pool)
                .await?;

                tracing::info!(event_id = %event_id, "subscription deleted");
            }
            "invoice.payment_failed" => {
                let customer_id = event["data"]["object"]["customer"].as_str().unwrap_or("");
                sqlx::query(
                    "UPDATE users SET subscription_status = 'past_due', \
                     subscription_updated_at = NOW() WHERE stripe_customer_id = $1",
                )
                .bind(customer_id)
                .execute(pool)
                .await?;

                tracing::warn!(event_id = %event_id, customer = %customer_id, "invoice payment failed");
            }
            other => {
                tracing::debug!(event_id = %event_id, %other, "ignored stripe event");
            }
        }
        Ok(())
    }
    .await;

    match handle_result {
        Ok(()) => {
            sqlx::query("UPDATE stripe_events SET processed = TRUE WHERE id = $1")
                .bind(&event_id)
                .execute(pool)
                .await
                .map_err(|e| ApiError::Internal(e.into()))?;
        }
        Err(e) => {
            let err_str = e.to_string();
            tracing::error!(event_id = %event_id, error = %err_str, "stripe event handler failed");
            sqlx::query("UPDATE stripe_events SET error = $1 WHERE id = $2")
                .bind(&err_str)
                .bind(&event_id)
                .execute(pool)
                .await
                .ok();
            return Err(ApiError::Internal(anyhow::anyhow!(err_str)));
        }
    }

    Ok(StatusCode::OK)
}

