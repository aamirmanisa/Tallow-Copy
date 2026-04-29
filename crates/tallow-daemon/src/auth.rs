use axum::{
    body::Body,
    extract::State,
    http::Request,
    middleware::Next,
    response::Response,
};
use std::sync::Arc;

use crate::AppState;

/// Auth middleware stub — full implementation in Task 3.
/// For now, this passes all requests through (no auth enforcement).
pub async fn auth_middleware(
    _state: State<Arc<AppState>>,
    req: Request<Body>,
    next: Next,
) -> Response {
    // TODO(Task 3): Implement bearer token validation
    next.run(req).await
}
