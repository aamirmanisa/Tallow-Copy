//! Database connection pool stub.
//!
//! Real implementation will use `sqlx::PgPool` against the schema in
//! `hackthecart/schema/`. For now this is a placeholder so handlers can depend on
//! a `Db` type without requiring a live Postgres instance.

use std::sync::Arc;

#[derive(Clone, Debug, Default)]
pub struct Db {
    /// Connection string. Empty in dummy mode.
    pub url: Arc<String>,
}

impl Db {
    /// Build a dummy pool. Reads `DATABASE_URL` if set, otherwise uses an
    /// empty placeholder. No actual connection is opened.
    pub async fn connect() -> anyhow::Result<Self> {
        let url = std::env::var("DATABASE_URL").unwrap_or_default();
        Ok(Self { url: Arc::new(url) })
    }
}
