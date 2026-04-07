use async_trait::async_trait;
use serde::Serialize;

#[async_trait]
pub trait Mailer: Send + Sync {
    async fn send(&self, msg: EmailMessage) -> anyhow::Result<()>;
}

#[derive(Debug, Clone, Serialize)]
pub struct EmailMessage {
    pub from: String,
    pub to: Vec<String>,
    pub subject: String,
    pub html: String,
    pub text: Option<String>,
    pub reply_to: Option<String>,
}

pub struct ResendMailer {
    api_key: String,
    default_from: String,
    client: reqwest::Client,
}

impl ResendMailer {
    pub fn from_env() -> anyhow::Result<Self> {
        Ok(Self {
            api_key: std::env::var("RESEND_API_KEY")?,
            default_from: std::env::var("EMAIL_FROM")
                .unwrap_or_else(|_| "HackTheCart <noreply@hackthecart.app>".into()),
            client: reqwest::Client::new(),
        })
    }

    pub fn default_from(&self) -> &str {
        &self.default_from
    }
}

#[async_trait]
impl Mailer for ResendMailer {
    async fn send(&self, msg: EmailMessage) -> anyhow::Result<()> {
        let response = self.client
            .post("https://api.resend.com/emails")
            .bearer_auth(&self.api_key)
            .json(&msg)
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            anyhow::bail!("Resend API error {}: {}", status, body);
        }

        Ok(())
    }
}

/// Dry-run mailer for tests and development
pub struct LogMailer;

#[async_trait]
impl Mailer for LogMailer {
    async fn send(&self, msg: EmailMessage) -> anyhow::Result<()> {
        tracing::info!("[DRY RUN] Would send email: to={:?} subject={}", msg.to, msg.subject);
        Ok(())
    }
}

pub mod templates;
