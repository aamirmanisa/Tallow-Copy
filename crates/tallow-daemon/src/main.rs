use std::sync::Arc;
use std::time::Instant;

use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

mod auth;
mod config;
mod routes;

/// Central application state shared across all request handlers.
/// All fields wrapped in Arc to satisfy axum's State: Clone requirement.
pub struct AppState {
    pub config: config::Config,
    pub start_time: Instant,
    // PLACEHOLDER (Plan 03-02): pub db: Option<Arc<tokio::sync::Mutex<rusqlite::Connection>>>,
    // PLACEHOLDER (Plan 03-02): pub progress_tx: Option<tokio::sync::broadcast::Sender<ProgressEvent>>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize tracing subscriber (reads RUST_LOG env var)
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("tallow_daemon=info")),
        )
        .init();

    // Load config (generates token if first run)
    let mut cfg = config::Config::load_or_create()?;
    tracing::info!("Config loaded. Data dir: {:?}", cfg.data_dir);

    // Build app state
    let state = Arc::new(AppState {
        config: cfg.clone(),
        start_time: Instant::now(),
    });

    // Build router
    let app = routes::create_router(state);

    // Bind to a random available port on 127.0.0.1 only (no network exposure)
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let local_addr = listener.local_addr()?;
    cfg.port = local_addr.port();
    cfg.bind_addr = format!("127.0.0.1:{}", cfg.port);

    println!("tallow-daemon v{}", env!("CARGO_PKG_VERSION"));
    println!("Listening on http://{}", local_addr);
    println!("Token file: {}", cfg.token_path.display());

    // Serve with graceful shutdown on Ctrl-C
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn shutdown_signal() {
    tokio::signal::ctrl_c()
        .await
        .expect("failed to install Ctrl-C handler");
    tracing::info!("Shutdown signal received, draining connections...");
}
