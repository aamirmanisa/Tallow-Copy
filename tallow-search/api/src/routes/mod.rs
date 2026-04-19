use axum::Router;
use axum::middleware;
use crate::state::AppState;

mod health;
pub mod auth;
pub mod export;
mod proxies;
mod search;
mod analyze;
mod jobs;
mod presets;
mod execute;
mod results;
mod sse;
mod webhooks;
pub mod alerts;
mod push;
pub mod price_history;
pub mod changes;
pub mod product_search;
pub mod stores;
pub mod product_upc;

pub fn router(state: AppState) -> Router<AppState> {
    // Authenticated routes
    let authed = Router::new()
        .merge(jobs::routes())
        .merge(execute::routes())
        .merge(results::routes())
        .merge(export::routes())
        .merge(proxies::routes())
        .merge(webhooks::routes())
        .merge(alerts::routes())
        .merge(push::routes())
        .route_layer(middleware::from_fn_with_state(
            state,
            crate::auth::auth_middleware,
        ));

    // Public routes (no auth)
    Router::new()
        .merge(health::routes())
        .merge(auth::routes())
        .merge(search::routes())
        .merge(presets::routes())
        .merge(sse::routes())
        .merge(analyze::routes())
        .merge(price_history::routes())
        .merge(changes::routes())
        .merge(product_search::routes())
        .merge(stores::routes())
        .merge(product_upc::routes())
        .merge(authed)
}
