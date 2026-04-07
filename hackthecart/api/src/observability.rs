//! Observability: structured logging, OpenTelemetry traces, Sentry, Prometheus.

use tracing_subscriber::prelude::*;
use tracing_subscriber::EnvFilter;

/// Initialize tracing, OpenTelemetry, and Sentry.
///
/// Returns a Sentry guard that must be kept alive for the lifetime of the
/// process if Sentry is enabled (via `SENTRY_DSN` env var).
pub fn init_telemetry() -> anyhow::Result<Option<sentry::ClientInitGuard>> {
    // Sentry (if DSN set)
    let sentry_guard = std::env::var("SENTRY_DSN").ok().map(|dsn| {
        sentry::init((
            dsn,
            sentry::ClientOptions {
                release: sentry::release_name!(),
                traces_sample_rate: 0.1,
                environment: Some(
                    std::env::var("APP_ENV")
                        .unwrap_or_else(|_| "dev".into())
                        .into(),
                ),
                ..Default::default()
            },
        ))
    });

    // OpenTelemetry OTLP exporter (if endpoint set)
    let otel_layer = if let Ok(endpoint) = std::env::var("OTEL_EXPORTER_OTLP_ENDPOINT") {
        use opentelemetry::trace::TracerProvider as _;
        use opentelemetry_otlp::WithExportConfig;
        let exporter = opentelemetry_otlp::SpanExporter::builder()
            .with_http()
            .with_endpoint(endpoint)
            .build()?;
        let provider = opentelemetry_sdk::trace::TracerProvider::builder()
            .with_batch_exporter(exporter, opentelemetry_sdk::runtime::Tokio)
            .build();
        let tracer = provider.tracer("hackthecart-api");
        Some(tracing_opentelemetry::layer().with_tracer(tracer))
    } else {
        None
    };

    let fmt_layer = tracing_subscriber::fmt::layer().json();
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    let registry = tracing_subscriber::registry()
        .with(filter)
        .with(fmt_layer)
        .with(otel_layer);

    if sentry_guard.is_some() {
        registry
            .with(sentry::integrations::tracing::layer())
            .init();
    } else {
        registry.init();
    }

    Ok(sentry_guard)
}
