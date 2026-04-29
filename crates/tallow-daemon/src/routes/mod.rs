use axum::{middleware, routing::get, Router};
use std::sync::Arc;
use tower_http::trace::TraceLayer;

use crate::auth;
use crate::AppState;

pub mod health;
// pub mod jobs;   // Plan 03-02
// pub mod sse;    // Plan 03-02

/// Create the axum Router with all route handlers and middleware.
///
/// Route layout:
///   - GET /health        → unauthenticated (exempted inside auth middleware)
///   - All other routes   → authenticated via bearer token
///
/// The auth middleware layer is applied via `route_layer` after /health is registered.
/// In axum 0.7, the middleware runs for all routes but the auth_middleware
/// function itself exempts `/health` by checking the request path.
pub fn create_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/health", get(health::health_handler))
        // Future routes (Plans 03-02, 03-03):
        // .route("/jobs", get(jobs::list).post(jobs::create))
        // .route("/jobs/{id}", get(jobs::get))
        // .route("/jobs/{id}/history", get(jobs::history))
        // .route("/events", get(sse::stream))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth::auth_middleware,
        ))
        .with_state(state)
        .layer(TraceLayer::new_for_http())
}
