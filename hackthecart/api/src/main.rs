use std::sync::Arc;

use hackthecart_api::{build_router, config::Config, state::AppState};
use tokio::net::TcpListener;
use tokio::signal;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::registry()
        .with(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "hackthecart_api=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer().json())
        .init();

    // Subcommand: validate-config
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 && args[1] == "validate-config" {
        match Config::from_env() {
            Ok(cfg) => {
                println!("Configuration loaded successfully:");
                println!("{:#?}", cfg);
                let warnings = cfg.validate();
                if warnings.is_empty() {
                    println!("\nNo warnings. All optional config present.");
                } else {
                    println!("\nWarnings ({}):", warnings.len());
                    for w in &warnings {
                        println!("  - {}", w);
                    }
                }
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("Configuration error: {}", e);
                std::process::exit(1);
            }
        }
    }

    let config = match Config::from_env() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Configuration error: {}", e);
            std::process::exit(1);
        }
    };

    for warning in config.validate() {
        tracing::warn!("{}", warning);
    }

    let state = Arc::new(AppState::new().await?);
    let app = build_router(state);

    let listener = TcpListener::bind(&config.addr).await?;
    tracing::info!(addr = %config.addr, "hackthecart-api listening");

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;

    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c().await.expect("install ctrl_c handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("install signal handler")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutdown signal received");
}
