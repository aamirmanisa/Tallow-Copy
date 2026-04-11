use std::env;

#[derive(Debug)]
pub struct Config {
    pub database_url: String,
    pub addr: String,
    pub stripe_secret_key: Option<String>,
    pub stripe_webhook_secret: Option<String>,
    pub resend_api_key: Option<String>,
    pub session_signing_key: String,
    pub magic_link_secret: String,
    pub webauthn_rp_id: String,
    pub webauthn_rp_origin: String,
    pub cors_allowed_origins: Vec<String>,
    pub sentry_dsn: Option<String>,
    pub otel_endpoint: Option<String>,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let is_release = !cfg!(debug_assertions);

        // Required in release; falls back to local dev default in debug
        let database_url = env::var("DATABASE_URL").or_else(|_| {
            if is_release {
                Err("DATABASE_URL is required in release builds".to_string())
            } else {
                Ok("postgres://hackthecart:dev@localhost:5432/hackthecart".to_string())
            }
        })?;

        // Required in release only
        let session_signing_key = env::var("SESSION_SIGNING_KEY").or_else(|_| {
            if is_release {
                Err("SESSION_SIGNING_KEY is required in release builds".to_string())
            } else {
                Ok("dev-insecure-session-key-change-me".to_string())
            }
        })?;

        let magic_link_secret = env::var("HACKTHECART_MAGIC_LINK_SECRET").or_else(|_| {
            if is_release {
                Err("HACKTHECART_MAGIC_LINK_SECRET is required in release builds".to_string())
            } else {
                Ok("dev-insecure-magic-link-secret-change-me".to_string())
            }
        })?;

        Ok(Self {
            database_url,
            addr: env::var("HACKTHECART_API_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".into()),
            stripe_secret_key: env::var("STRIPE_SECRET_KEY").ok(),
            stripe_webhook_secret: env::var("STRIPE_WEBHOOK_SECRET").ok(),
            resend_api_key: env::var("RESEND_API_KEY").ok(),
            session_signing_key,
            magic_link_secret,
            webauthn_rp_id: env::var("WEBAUTHN_RP_ID").unwrap_or_else(|_| "localhost".into()),
            webauthn_rp_origin: env::var("WEBAUTHN_RP_ORIGIN")
                .unwrap_or_else(|_| "http://localhost:4321".into()),
            cors_allowed_origins: env::var("CORS_ALLOWED_ORIGINS")
                .unwrap_or_else(|_| "http://localhost:4321,https://hackthecart.app".into())
                .split(',')
                .map(|s| s.trim().to_string())
                .collect(),
            sentry_dsn: env::var("SENTRY_DSN").ok(),
            otel_endpoint: env::var("OTEL_EXPORTER_OTLP_ENDPOINT").ok(),
        })
    }

    pub fn validate(&self) -> Vec<String> {
        let mut warnings = Vec::new();

        if self.stripe_secret_key.is_none() {
            warnings.push("STRIPE_SECRET_KEY not set - billing endpoints will fail".into());
        }
        if self.stripe_webhook_secret.is_none() {
            warnings.push("STRIPE_WEBHOOK_SECRET not set - webhooks will be rejected".into());
        }
        if self.resend_api_key.is_none() {
            warnings.push("RESEND_API_KEY not set - emails will be logged only (LogMailer)".into());
        }
        if self.sentry_dsn.is_none() {
            warnings.push("SENTRY_DSN not set - error reporting disabled".into());
        }
        if self.otel_endpoint.is_none() {
            warnings
                .push("OTEL_EXPORTER_OTLP_ENDPOINT not set - distributed tracing disabled".into());
        }

        warnings
    }
}
