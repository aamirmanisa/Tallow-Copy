use axum::Router;
use axum::middleware;
use crate::state::AppState;

mod health;
pub mod auth;
pub mod export;
mod proxies;

pub fn router(state: AppState) -> Router<AppState> {
    let authed = Router::new()
        .merge(export::routes())
        .merge(proxies::routes())
        .route_layer(middleware::from_fn_with_state(
            state,
            crate::auth::auth_middleware,
        ));

    Router::new()
        .merge(health::routes())
        .merge(auth::routes())
        .merge(authed)
}
