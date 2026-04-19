use axum::Router;
use tower_http::cors::CorsLayer;
use tracing_subscriber::EnvFilter;

mod config;
mod discovery;
mod meili;
mod models;
mod state;
mod auth;
mod db;
mod engine;
mod proxy;
mod routes;
mod scheduler;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let cfg = config::Config::from_env();
    let port = cfg.port;

    let state = state::AppState::new(cfg).await.expect("Failed to initialize");
    db::postgres::run_migrations(&state.pg).await.expect("Postgres migrations failed");

    // Start scheduled export background task
    scheduler::start(state.clone());

    let app = Router::new()
        .nest("/api/v1", routes::router(state.clone()))
        .layer(CorsLayer::permissive())
        .with_state(state);

    let addr = format!("0.0.0.0:{port}");
    tracing::info!("Tallow Search API on {addr}");
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
