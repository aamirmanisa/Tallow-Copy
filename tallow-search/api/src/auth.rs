use sha2::{Sha256, Digest};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: Uuid,
    pub username: String,
}

pub fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn generate_token() -> String {
    use rand::Rng;
    let mut bytes = [0u8; 32];
    rand::rng().fill(&mut bytes);
    hex::encode(bytes)
}

pub async fn auth_middleware(
    axum::extract::State(state): axum::extract::State<crate::state::AppState>,
    mut request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Result<axum::response::Response, axum::http::StatusCode> {
    let auth_header = request
        .headers()
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));

    let token = match auth_header {
        Some(t) => t,
        None => return Err(axum::http::StatusCode::UNAUTHORIZED),
    };

    let token_hash = hash_token(token);

    let row = sqlx_core::query::query("SELECT id, username FROM users WHERE token_hash = $1")
        .bind(&token_hash)
        .fetch_optional(&state.pg)
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

    match row {
        Some(row) => {
            use sqlx_core::row::Row;
            let id: Uuid = row.try_get("id").map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
            let username: String = row.try_get("username").map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
            request.extensions_mut().insert(AuthUser { id, username });
            Ok(next.run(request).await)
        }
        None => Err(axum::http::StatusCode::UNAUTHORIZED),
    }
}
