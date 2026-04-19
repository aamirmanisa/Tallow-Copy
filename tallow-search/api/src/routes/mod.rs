use axum::Router;
use crate::state::AppState;

mod health;
pub mod auth;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(health::routes())
        .merge(auth::routes())
}
