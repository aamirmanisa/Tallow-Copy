use axum::Router;
use crate::state::AppState;

mod health;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(health::routes())
}
