use axum::{Router, routing::get, extract::{State, Path}};
use axum::response::sse::{Event, Sse};
use futures::stream::Stream;
use uuid::Uuid;
use std::convert::Infallible;

use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/sse/jobs/{id}", get(job_sse))
}

async fn job_sse(
    State(state): State<AppState>,
    Path(job_id): Path<Uuid>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let mut rx = state.progress_tx.subscribe();

    let stream = async_stream::stream! {
        loop {
            match rx.recv().await {
                Ok(progress) => {
                    if progress.job_id != job_id {
                        continue;
                    }
                    let data = serde_json::to_string(&progress).unwrap_or_default();
                    yield Ok(Event::default().event("progress").data(data));

                    if progress.status == "completed" || progress.status == "failed" {
                        break;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                    tracing::warn!("SSE lagged {n} messages for job {job_id}");
                    continue;
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                    break;
                }
            }
        }
    };

    Sse::new(stream).keep_alive(
        axum::response::sse::KeepAlive::new()
            .interval(std::time::Duration::from_secs(15))
            .text("ping"),
    )
}
