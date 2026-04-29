use axum::{
    http::StatusCode,
    middleware, routing::get,
    Router,
};
use std::sync::Arc;
use tower_http::trace::TraceLayer;

use crate::auth;
use crate::AppState;

pub mod health;
pub mod jobs;   // Plan 03-02
// pub mod sse;    // Plan 03-02

/// Catch-all handler for unmatched routes.
/// Returns 404; auth enforcement happens in the middleware layer
/// which runs before this handler.
async fn catch_all() -> (StatusCode, &'static str) {
    (StatusCode::NOT_FOUND, "Not found")
}

/// Create the axum Router with all route handlers and middleware.
///
/// Route layout:
///   - GET /health        → unauthenticated (exempted inside auth middleware)
///   - POST /jobs          → create a new job (authenticated)
///   - GET /jobs           → list all jobs (authenticated)
///   - GET /jobs/{id}      → get a single job (authenticated)
///   - GET /jobs/{id}/history → get job audit trail (authenticated)
///   - GET /{*rest}       → catch-all (requires auth, returns 404)
///
/// The auth middleware layer is applied via `route_layer` to all routes
/// including the catch-all. The auth_middleware function exempts `/health`.
pub fn create_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/health", get(health::health_handler))
        // Job CRUD routes
        .route("/jobs", get(jobs::list_jobs_handler).post(jobs::create_job_handler))
        .route("/jobs/{id}", get(jobs::get_job_handler))
        .route("/jobs/{id}/history", get(jobs::get_job_history_handler))
        // Catch-all: auth middleware intercepts unauthenticated requests before this handler
        .route("/*rest", get(catch_all))
        // Future routes (Plan 03-03) will be added before the route_layer:
        // .route("/events", get(sse::sse_handler))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth::auth_middleware,
        ))
        .with_state(state)
        .layer(TraceLayer::new_for_http())
}
