//! hackthecart-fastembed — minimal Axum HTTP sidecar serving BAAI/bge-small-en-v1.5
//! Listens on 127.0.0.1:8090. POST /embed {texts: [String]} -> {vectors: [[f32; 384]]}.
use axum::{extract::State, http::StatusCode, response::IntoResponse, routing::post, Json, Router};
use fastembed::{EmbeddingModel, InitOptions, TextEmbedding};
use serde::{Deserialize, Serialize};
use std::{net::SocketAddr, sync::Arc};
use tokio::sync::Mutex;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::trace::TraceLayer;
use tracing_subscriber::EnvFilter;

#[derive(Clone)]
struct AppState {
    model: Arc<Mutex<TextEmbedding>>,
}

#[derive(Deserialize)]
struct EmbedRequest {
    texts: Vec<String>,
}

#[derive(Serialize)]
struct EmbedResponse {
    vectors: Vec<Vec<f32>>,
    dim: usize,
    count: usize,
}

#[derive(Serialize)]
struct ErrorResponse {
    error: String,
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    model: &'static str,
    dim: usize,
}

async fn embed(
    State(state): State<AppState>,
    Json(req): Json<EmbedRequest>,
) -> Result<Json<EmbedResponse>, (StatusCode, Json<ErrorResponse>)> {
    if req.texts.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "texts must be non-empty".into() }),
        ));
    }
    if req.texts.len() > 256 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "max 256 texts per request".into() }),
        ));
    }
    let mut model = state.model.lock().await;
    let vectors = model.embed(req.texts.clone(), None).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse { error: format!("embed failed: {e}") }),
        )
    })?;
    let dim = vectors.first().map(|v| v.len()).unwrap_or(0);
    let count = vectors.len();
    Ok(Json(EmbedResponse { vectors, dim, count }))
}

async fn health(State(state): State<AppState>) -> impl IntoResponse {
    let _ = state.model.lock().await;
    Json(HealthResponse { status: "ok", model: "BAAI/bge-small-en-v1.5", dim: 384 })
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    tracing::info!("loading BAAI/bge-small-en-v1.5 ...");
    let model = TextEmbedding::try_new(
        InitOptions::new(EmbeddingModel::BGESmallENV15).with_show_download_progress(true),
    )?;
    let state = AppState { model: Arc::new(Mutex::new(model)) };
    tracing::info!("model loaded.");

    let app = Router::new()
        .route("/embed", post(embed))
        .route("/health", axum::routing::get(health))
        .with_state(state)
        .layer(RequestBodyLimitLayer::new(4 * 1024 * 1024))
        .layer(TraceLayer::new_for_http());

    let addr: SocketAddr = "127.0.0.1:8090".parse()?;
    tracing::info!("hackthecart-fastembed listening on {addr}");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
