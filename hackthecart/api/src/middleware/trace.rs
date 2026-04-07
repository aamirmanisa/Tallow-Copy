//! OpenTelemetry-friendly tracing middleware. Creates a span per request
//! with method, path, and response status. Hook your OTEL exporter into
//! `tracing_subscriber` in `main.rs` to ship spans.

use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;
use tracing::Instrument;

pub async fn trace_request(req: Request, next: Next) -> Response {
    let method = req.method().clone();
    let uri = req.uri().clone();
    let span = tracing::info_span!(
        "http.request",
        http.method = %method,
        http.target = %uri.path(),
        http.status_code = tracing::field::Empty,
    );

    async move {
        let resp = next.run(req).await;
        tracing::Span::current().record("http.status_code", resp.status().as_u16());
        resp
    }
    .instrument(span)
    .await
}
