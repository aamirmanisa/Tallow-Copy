//! HackTheCart HTTP API library — exposes scraping/matching/pricing modules over REST.

pub mod auth;
pub mod cache;
pub mod config;
// pub mod db; // REMOVED: dead module — AppState uses sqlx::PgPool directly
pub mod error;
pub mod middleware;
pub mod models;
pub mod observability;
pub mod openapi;
pub mod query_parser;
pub mod routes;
pub mod seed;
pub mod state;

use axum::extract::Request;
use axum::http::{HeaderName, HeaderValue, Method};
use axum::routing::{get, post};
use axum::Router;
use std::sync::Arc;
use std::time::Duration;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::trace::TraceLayer;

const X_REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use crate::middleware::auth::require_auth;
use crate::middleware::rate_limit::governor_layer;
use crate::state::AppState;

#[derive(OpenApi)]
#[openapi(
    paths(
        routes::health::health,
        routes::health::ready,
        routes::products::get_product,
        routes::products::search_products,
        routes::prices::current_prices,
        routes::prices::price_history,
        routes::basket::optimize_basket,
        routes::watchlist::list_watchlists,
        routes::alerts::list_alerts,
        routes::stores::stores_near,
        routes::receipts::upload_receipt,
        routes::receipts::get_receipt,
        routes::receipts::list_receipts,
    ),
    components(schemas(
        models::Product,
        models::ProductSearchResult,
        models::Price,
        models::PriceHistoryPoint,
        models::Recipe,
        models::OptimizedBasket,
        models::Store,
        models::Watchlist,
        models::Alert,
        error::ApiErrorBody,
        routes::receipts::UploadResponse,
        routes::receipts::ReceiptDetails,
        routes::receipts::ReceiptItemSummary,
        routes::receipts::ReceiptSummary,
    )),
    tags(
        (name = "health", description = "Liveness/readiness probes"),
        (name = "products", description = "Product catalog and search"),
        (name = "prices", description = "Pricing and history"),
        (name = "basket", description = "Recipe → cheapest basket"),
        (name = "stores", description = "Store geo lookup"),
        (name = "watchlists", description = "User watchlists"),
        (name = "alerts", description = "User alerts"),
        (name = "receipts", description = "Receipt upload and OCR"),
    )
)]
pub struct ApiDoc;

/// Build the full Axum router with all middleware and routes.
pub fn build_router(state: Arc<AppState>) -> Router {
    // ---- Public API v1 routes (no auth required) ---------------------------
    // Search + product reads + price reads + store lookup are anonymous.
    let public_api_v1: Router<Arc<AppState>> = Router::new()
        .route(
            "/products/search",
            get(routes::products::search_products),
        )
        .route("/search", get(routes::search::search))
        .route(
            "/search/typeahead",
            get(routes::typeahead::typeahead),
        )
        .route("/products/{id}", get(routes::products::get_product))
        .route("/product/{slug}", get(routes::search::product_detail))
        .route("/prime/{id}", post(routes::prime::prime))
        .route("/products/{id}/prices", get(routes::prices::current_prices))
        .route("/products/{id}/history", get(routes::prices::price_history))
        .route("/stores/near/{zip}", get(routes::stores::stores_near))
        .route("/stores", get(routes::store_profile::list_stores))
        .route("/stores/{chain}", get(routes::store_profile::store_profile))
        .route(
            "/recipe-to-basket",
            post(routes::recipe_to_basket::recipe_to_basket),
        )
        .route(
            "/stores/{chain}/{zip}",
            get(routes::store_profile::store_profile_zip),
        )
        .route(
            "/product-search",
            get(routes::product_search::product_search),
        )
        .route("/equivalents/{id}", get(routes::equivalents::equivalents))
        .route("/typeahead", get(routes::typeahead::typeahead))
        .route("/health", get(routes::health::health))
        .route(
            "/honesty-audit.json",
            get(routes::honesty_audit::honesty_audit),
        )
        // SSE streams are unauthenticated reads of public price data.
        .route(
            "/sse/product/{id}",
            get(routes::sse::product_stream_appstate),
        );

    // Stripe webhook bypasses auth (verified by signature) but is rate-limited.
    let stripe_webhook_router: Router<Arc<AppState>> = Router::new()
        .route("/billing/webhook", post(routes::billing::stripe_webhook))
        .layer(governor_layer(20, 5));

    // GDPR consent — anonymous, but rate-limited.
    let consent_router: Router<Arc<AppState>> = Router::new()
        .route("/consent", post(routes::gdpr::record_consent))
        .layer(governor_layer(60, 10));

    // ---- Authed API v1 routes ---------------------------------------------
    let authed_api_v1: Router<Arc<AppState>> = Router::new()
        .merge(routes::receipts::router())
        .merge(routes::allergens::router())
        .route("/watchlists", get(routes::watchlist::list_watchlists))
        .route("/alerts", get(routes::alerts::list_alerts))
        .route("/basket/optimize", post(routes::basket::optimize_basket))
        .route("/billing/checkout", post(routes::billing::create_checkout))
        .route("/billing/portal", post(routes::billing::create_portal))
        .route("/account/export", post(routes::gdpr::export_data))
        .route("/account/delete", post(routes::gdpr::request_deletion))
        .route("/account/rectify", post(routes::gdpr::rectify_data))
        .route(
            "/sse/watchlist",
            get(routes::sse::watchlist_stream_appstate),
        )
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            require_auth,
        ))
        .layer(axum::Extension(state.sessions.clone()))
        .layer(axum::Extension(state.api_keys.clone()));

    // ---- Auth routes (mounted on AppState via shims) -----------------------
    use crate::auth::routes as ar;
    let auth_branch: Router<Arc<AppState>> = Router::new()
        // Stricter limit on magic-link requests (anti-spam).
        .merge(
            Router::new()
                .route(
                    "/auth/magic-link/request",
                    post(ar::magic_link_request_appstate),
                )
                .layer(governor_layer(5, 1)),
        )
        .route(
            "/auth/passkey/register/start",
            post(ar::passkey_register_start_appstate),
        )
        .route(
            "/auth/passkey/register/finish",
            post(ar::passkey_register_finish_appstate),
        )
        .route(
            "/auth/passkey/login/start",
            post(ar::passkey_login_start_appstate),
        )
        .route(
            "/auth/passkey/login/finish",
            post(ar::passkey_login_finish_appstate),
        )
        .route("/auth/magic-link/verify", get(ar::magic_link_verify_appstate))
        .route("/auth/logout", post(ar::logout_appstate))
        .route("/auth/me", get(ar::me_appstate));

    // ---- Health (public) ---------------------------------------------------
    let health_router: Router<Arc<AppState>> = routes::health::router();

    // ---- CORS --------------------------------------------------------------
    let allowed_origins = std::env::var("CORS_ALLOWED_ORIGINS")
        .unwrap_or_else(|_| "http://localhost:4321,https://hackthecart.com,https://www.hackthecart.com".to_string())
        .split(',')
        .filter_map(|s| HeaderValue::from_str(s.trim()).ok())
        .collect::<Vec<_>>();

    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(allowed_origins))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            axum::http::header::CONTENT_TYPE,
            axum::http::header::AUTHORIZATION,
            axum::http::header::ACCEPT,
            axum::http::HeaderName::from_static("x-api-key"),
        ])
        .allow_credentials(true)
        .max_age(Duration::from_secs(3600));

    // ---- Compose -----------------------------------------------------------
    let api_v1 = Router::new()
        .merge(public_api_v1)
        .merge(stripe_webhook_router)
        .merge(consent_router)
        .merge(routes::images::router())
        .merge(routes::facet_search::router())
        .merge(crate::routes::nutrition::router())
        .merge(crate::routes::novel_filters::router())
        .merge(crate::routes::flipp::router())
        .merge(authed_api_v1);

    let (prometheus_layer, prometheus_handle) =
        axum_prometheus::PrometheusMetricLayer::pair();

    let stateful = Router::new()
        .merge(health_router)
        .merge(auth_branch)
        .nest("/api/v1", api_v1)
        .route(
            "/metrics",
            get(move || {
                let handle = prometheus_handle.clone();
                async move { handle.render() }
            }),
        )
        .with_state(state)
        // Outer layers: compression, default rate-limit, CORS, tracing, request-id, metrics.
        .layer(CompressionLayer::new().br(true))
        .layer(governor_layer(500, 100))
        .layer(cors)
        .layer(prometheus_layer)
        .layer(PropagateRequestIdLayer::new(X_REQUEST_ID.clone()))
        .layer(
            TraceLayer::new_for_http().make_span_with(|request: &Request| {
                let request_id = request
                    .headers()
                    .get("x-request-id")
                    .and_then(|h| h.to_str().ok())
                    .unwrap_or("unknown");
                tracing::info_span!(
                    "request",
                    method = %request.method(),
                    uri = %request.uri(),
                    request_id = %request_id
                )
            }),
        )
        .layer(SetRequestIdLayer::new(X_REQUEST_ID.clone(), MakeRequestUuid));

    let swagger: Router = SwaggerUi::new("/swagger-ui")
        .url("/api-docs/openapi.json", ApiDoc::openapi())
        .into();

    stateful.merge(swagger)
}
