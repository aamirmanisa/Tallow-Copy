//! Server-side imgproxy URL signing.
//!
//! POST /api/v1/sign-image
//!   { "url": "...", "width": 400, "height": 400 }
//! Returns: { "signed_url": "..." }
//!
//! IMGPROXY_KEY and IMGPROXY_SALT must be set (hex-encoded). The signature is
//! HMAC-SHA256(key, salt || path), base64url-encoded, prepended to the path.

use std::sync::Arc;

use axum::extract::State;
use axum::routing::post;
use axum::{Json, Router};
use hmac::{Hmac, Mac};
use sha2::Sha256;

use crate::error::ApiError;
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/sign-image", post(sign_image_url))
}

#[derive(serde::Deserialize)]
pub struct SignRequest {
    pub url: String,
    pub width: u32,
    pub height: u32,
}

#[derive(serde::Serialize)]
pub struct SignResponse {
    pub signed_url: String,
}

fn b64url_encode(bytes: &[u8]) -> String {
    use base64_url::encode;
    encode(bytes)
}

pub async fn sign_image_url(
    State(_state): State<Arc<AppState>>,
    Json(req): Json<SignRequest>,
) -> Result<Json<SignResponse>, ApiError> {
    let key = std::env::var("IMGPROXY_KEY")
        .map_err(|_| ApiError::Internal(anyhow::anyhow!("IMGPROXY_KEY not set")))?;
    let salt = std::env::var("IMGPROXY_SALT")
        .map_err(|_| ApiError::Internal(anyhow::anyhow!("IMGPROXY_SALT not set")))?;

    let key_bytes = hex::decode(&key)
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("invalid IMGPROXY_KEY hex: {}", e)))?;
    let salt_bytes = hex::decode(&salt)
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("invalid IMGPROXY_SALT hex: {}", e)))?;

    // Build the path: /resize:fit:W:H/format:avif/base64url(url)
    let encoded = b64url_encode(req.url.as_bytes());
    let path = format!("/resize:fit:{}:{}/format:avif/{}", req.width, req.height, encoded);

    // Sign with HMAC-SHA256(key, salt || path)
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(&key_bytes)
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("hmac key error: {}", e)))?;
    mac.update(&salt_bytes);
    mac.update(path.as_bytes());
    let signature = b64url_encode(&mac.finalize().into_bytes());

    let signed_url = format!("/{}{}", signature, path);
    Ok(Json(SignResponse { signed_url }))
}
