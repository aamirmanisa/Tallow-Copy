use std::sync::Arc;

use axum::extract::{FromRequestParts, Request};
use axum::http::header::{AUTHORIZATION, COOKIE};
use axum::http::request::Parts;
use axum::middleware::Next;
use axum::response::Response;
use uuid::Uuid;

use crate::auth::api_key_store::ApiKeyStore;
use crate::auth::api_keys::{KEY_PREFIX_LIVE, KEY_PREFIX_TEST};
use crate::auth::sessions::SessionManager;
use crate::error::ApiError;

/// Resolved authenticated user, attached to the request extensions.
#[derive(Clone, Debug)]
pub struct AuthUser(pub Uuid);

impl<S: Send + Sync> FromRequestParts<S> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<AuthUser>()
            .cloned()
            .ok_or(ApiError::Unauthorized)
    }
}

/// Optional auth — returns `None` if no AuthUser is in extensions.
#[derive(Clone, Debug)]
pub struct OptionalAuthUser(pub Option<AuthUser>);

impl<S: Send + Sync> FromRequestParts<S> for OptionalAuthUser {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        Ok(OptionalAuthUser(parts.extensions.get::<AuthUser>().cloned()))
    }
}

/// Authentication middleware. Looks up either:
///   * `Authorization: Bearer <session-or-api-key>`
///   * `Cookie: session=<token>`
/// against the `SessionManager` (which must be present in request extensions).
/// Returns 401 on any failure path.
pub async fn require_auth(mut req: Request, next: Next) -> Result<Response, ApiError> {
    let sessions = req
        .extensions()
        .get::<Arc<SessionManager>>()
        .cloned()
        .ok_or(ApiError::Unauthorized)?;

    let token = extract_token(&req).ok_or(ApiError::Unauthorized)?;

    // API key path: tokens prefixed with `hackthecart_live_` / `hackthecart_test_`.
    let user_id = if token.starts_with(KEY_PREFIX_LIVE) || token.starts_with(KEY_PREFIX_TEST) {
        let store = req
            .extensions()
            .get::<Option<Arc<ApiKeyStore>>>()
            .cloned()
            .flatten()
            .ok_or(ApiError::Unauthorized)?;
        let (uid, _tier) = store.verify(&token).await.ok_or(ApiError::Unauthorized)?;
        uid
    } else {
        let session = sessions.get(&token).await.ok_or(ApiError::Unauthorized)?;
        // SessionManager::get already filters expired sessions.
        session.user_id
    };

    req.extensions_mut().insert(AuthUser(user_id));
    Ok(next.run(req).await)
}

fn extract_token(req: &Request) -> Option<String> {
    if let Some(h) = req.headers().get(AUTHORIZATION).and_then(|v| v.to_str().ok()) {
        if let Some(token) = h.strip_prefix("Bearer ") {
            return Some(token.to_string());
        }
    }
    if let Some(cookie) = req.headers().get(COOKIE).and_then(|v| v.to_str().ok()) {
        for part in cookie.split(';').map(str::trim) {
            if let Some(sid) = part.strip_prefix("session=") {
                return Some(sid.to_string());
            }
        }
    }
    None
}
