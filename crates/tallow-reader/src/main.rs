use std::sync::Arc;
use std::time::Instant;

use clap::Parser;
use tallow::browser::{BrowserPool, PoolConfig};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

mod auth;
mod config;
mod datadome;
mod engine;
mod routes;

/// Central application state shared across all request handlers.
pub struct AppState {
    pub config: config::Config,
    pub start_time: Instant,
    pub pool: Arc<BrowserPool>,
    pub tor_pool: Arc<BrowserPool>,
    pub shutdown_tx: tokio::sync::watch::Sender<bool>,
}

#[derive(Parser)]
#[command(name = "tallow-reader", version, about = "Protected Tallow extraction daemon")]
struct Cli {
    /// Max concurrent browser instances in each warm pool (direct + Tor).
    #[arg(long, default_value_t = 4)]
    pool_size: usize,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("tallow_reader=info")),
        )
        .init();

    // Load config (generates 64-hex bearer token on first run, 0600 perms)
    let mut cfg = config::Config::load_or_create()?;
    tracing::info!("Config loaded. Data dir: {:?}", cfg.data_dir);

    // Base browser config: headless + launch-level stealth flags. JS-level
    // evasion is applied per-page via StealthProfile in the engine.
    let stealth_browser = tallow::browser::BrowserConfig {
        stealth: true,
        ..Default::default()
    };

    // Direct egress pool (clear IP).
    let direct_pool_config = PoolConfig {
        max_size: cli.pool_size,
        browser_config: stealth_browser.clone(),
        recycle_on_release: true,
        ..Default::default()
    };
    let pool = Arc::new(BrowserPool::new(direct_pool_config).await?);

    // Tor egress pool (proxy-backed; selected per-request when anon=true).
    // Instances are created lazily on first acquire, so Tor only has to be up
    // when an anon request actually arrives.
    let tor_pool_config = PoolConfig {
        max_size: cli.pool_size,
        browser_config: stealth_browser,
        proxies: vec!["socks5://127.0.0.1:9050".to_string()],
        recycle_on_release: true,
        ..Default::default()
    };
    let tor_pool = Arc::new(BrowserPool::new(tor_pool_config).await?);

    tracing::info!(
        "Browser pools ready (direct max_size={}, tor max_size={})",
        cli.pool_size,
        cli.pool_size
    );

    // Shutdown channel (Ctrl-C or POST /shutdown)
    let (shutdown_tx, mut shutdown_rx) = tokio::sync::watch::channel(false);

    let state = Arc::new(AppState {
        config: cfg.clone(),
        start_time: Instant::now(),
        pool: Arc::clone(&pool),
        tor_pool: Arc::clone(&tor_pool),
        shutdown_tx: shutdown_tx.clone(),
    });

    let app = routes::create_router(state);

    // Bind to a random available port on 127.0.0.1 only (no network exposure).
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let local_addr = listener.local_addr()?;
    cfg.port = local_addr.port();
    cfg.bind_addr = format!("127.0.0.1:{}", cfg.port);

    // Write port to file for CLI/Python discovery (mirrors tallow-daemon).
    std::fs::write(&cfg.port_file, local_addr.port().to_string())?;
    tracing::info!("Port {} written to {:?}", local_addr.port(), cfg.port_file);

    println!("tallow-reader v{}", env!("CARGO_PKG_VERSION"));
    println!("Listening on http://{}", local_addr);
    println!("Token file: {}", cfg.token_path.display());
    println!("Use: Authorization: Bearer <token from token file>");

    // Serve with graceful shutdown (Ctrl-C or API shutdown).
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {},
                _ = shutdown_rx.changed() => {},
            }
            tracing::info!("Shutdown signal received, draining connections...");
        })
        .await?;

    Ok(())
}
