use axum::{
    body::Body,
    extract::State,
    http::{header, Method, Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Json, Response},
};
use serde_json::json;
use std::sync::Arc;

use crate::AppState;

/// Auth middleware — rejects requests without valid bearer token.
/// Exempts GET /health from authentication.
///
/// Applied as a route_layer on all routes. The exemption for /health
/// is handled inside the middleware itself (simple path check).
pub async fn auth_middleware(
    State(state): State<Arc<AppState>>,
    req: Request<Body>,
    next: Next,
) -> Response {
    // Exempt health endpoint from authentication
    if req.uri().path() == "/health" && req.method() == Method::GET {
        return next.run(req).await;
    }

    // Check Authorization header
    let auth_header = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");

    if !auth_header.starts_with("Bearer ") {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"error": "unauthorized", "detail": "missing Bearer token"})),
        )
            .into_response();
    }

    let token = &auth_header[7..]; // Strip "Bearer " prefix (7 chars)

    if token != state.config.token {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"error": "unauthorized", "detail": "invalid token"})),
        )
            .into_response();
    }

    next.run(req).await
}
