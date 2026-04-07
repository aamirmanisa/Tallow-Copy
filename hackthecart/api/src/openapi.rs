//! OpenAPI document + Swagger UI router.
//!
//! The full `#[derive(OpenApi)]` declaration lives in `lib.rs` as `ApiDoc`
//! to keep the path/component lists adjacent to the route modules. This file
//! provides a stable public entry point and a helper that mounts both the
//! JSON document and Swagger UI on a router.

use axum::Router;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

pub use crate::ApiDoc;

/// Build a router that serves `/openapi.json` and `/swagger-ui`.
pub fn serve_openapi() -> Router {
    let swagger: Router = SwaggerUi::new("/swagger-ui")
        .url("/openapi.json", ApiDoc::openapi())
        .into();
    swagger
}

/// Return the OpenAPI document as a pretty-printed JSON string. Useful for
/// `cargo run --bin hackthecart-api -- --emit-openapi` style flows that dump the
/// spec to disk for client codegen.
pub fn openapi_json() -> String {
    serde_json::to_string_pretty(&ApiDoc::openapi()).unwrap_or_default()
}
