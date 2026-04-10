//! GET /api/v1/sign-image — generate signed imgproxy URLs.
//!
//! Fixes the CRITICAL issue where image.ts uses /insecure/ prefix.
//! In production with IMGPROXY_KEY/SALT set, unsigned URLs return 403.
//! This endpoint generates HMAC-SHA256 signed URLs server-side.

use std::sync::Arc;

use axum::extract::{Query, State};
use axum::Json;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use crate::error::ApiError;
use crate::state::AppState;

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Deserialize)]
pub struct SignQuery {
    /// Original image URL to proxy.
    pub url: String,
    /// Desired width. Default 400.
    #[serde(default = "default_size")]
    pub w: u32,
    /// Desired height. Default 400.
    #[serde(default = "default_size")]
    pub h: u32,
}

fn default_size() -> u32 {
    400
}

#[derive(Debug, Serialize)]
pub struct SignResponse {
    pub signed_url: String,
}

pub async fn sign_image(
    State(_state): State<Arc<AppState>>,
    Query(q): Query<SignQuery>,
) -> Result<Json<SignResponse>, ApiError> {
    let key_hex = std::env::var("IMGPROXY_KEY").unwrap_or_default();
    let salt_hex = std::env::var("IMGPROXY_SALT").unwrap_or_default();
    let imgproxy_host =
        std::env::var("IMGPROXY_HOST").unwrap_or_else(|_| "https://img.hackthecart.app".into());

    // Base64url-encode the source URL
    let encoded_url = base64url_encode(q.url.as_bytes());

    // Build the processing path
    let path = format!("/resize:fit:{w}:{h}/format:avif/{encoded}", w = q.w, h = q.h, encoded = encoded_url);

    // If keys are set, compute HMAC-SHA256 signature; otherwise use /insecure/
    let signed_path = if !key_hex.is_empty()
        && !salt_hex.is_empty()
        && !key_hex.starts_with("REPLACE")
        && !salt_hex.starts_with("REPLACE")
    {
        let key_bytes = hex_decode(&key_hex).map_err(|_| {
            ApiError::Internal(anyhow::anyhow!("invalid IMGPROXY_KEY hex"))
        })?;
        let salt_bytes = hex_decode(&salt_hex).map_err(|_| {
            ApiError::Internal(anyhow::anyhow!("invalid IMGPROXY_SALT hex"))
        })?;

        // imgproxy signature: HMAC-SHA256(key, salt + path)
        let mut mac =
            HmacSha256::new_from_slice(&key_bytes).map_err(|e| {
                ApiError::Internal(anyhow::anyhow!("hmac init: {}", e))
            })?;
        mac.update(&salt_bytes);
        mac.update(path.as_bytes());
        let signature = mac.finalize().into_bytes();
        let sig_b64 = base64url_encode(&signature);

        format!("/{}{}", sig_b64, path)
    } else {
        // Dev mode: no keys set, use /insecure/ prefix
        format!("/insecure{}", path)
    };

    Ok(Json(SignResponse {
        signed_url: format!("{}{}", imgproxy_host, signed_path),
    }))
}

fn base64url_encode(input: &[u8]) -> String {
    use base64_url::base64;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(input)
}

fn hex_decode(hex: &str) -> Result<Vec<u8>, String> {
    hex::decode(hex).map_err(|e| format!("hex decode: {}", e))
}
