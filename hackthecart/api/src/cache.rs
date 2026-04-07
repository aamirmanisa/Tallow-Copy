//! Redis/Dragonfly-backed cache client.
//!
//! Wraps `deadpool_redis` with a small JSON-serialization helper. The cache is
//! optional: if `REDIS_URL`/`DRAGONFLY_URL` is unreachable at startup, the
//! client silently falls back to a no-op so the API still boots.

use std::sync::Arc;
use serde::{Serialize, de::DeserializeOwned};
use tracing::warn;

#[derive(Clone)]
pub struct CacheClient {
    pool: Option<Arc<deadpool_redis::Pool>>,
}

impl CacheClient {
    pub async fn from_env() -> Self {
        let redis_url = std::env::var("REDIS_URL")
            .or_else(|_| std::env::var("DRAGONFLY_URL"))
            .unwrap_or_else(|_| "redis://localhost:6379".into());

        match deadpool_redis::Config::from_url(&redis_url).create_pool(Some(deadpool_redis::Runtime::Tokio1)) {
            Ok(pool) => {
                tracing::info!("Connected to Redis/Dragonfly at {}", redis_url);
                Self { pool: Some(Arc::new(pool)) }
            }
            Err(e) => {
                warn!("Failed to connect to Redis: {}. Cache disabled.", e);
                Self { pool: None }
            }
        }
    }

    /// Construct a disabled (no-op) cache client. Useful for tests.
    pub fn disabled() -> Self {
        Self { pool: None }
    }

    pub async fn get<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let pool = self.pool.as_ref()?;
        let mut conn = pool.get().await.ok()?;
        let json: Option<String> = deadpool_redis::redis::cmd("GET")
            .arg(key)
            .query_async(&mut conn)
            .await
            .ok();
        json.and_then(|j| serde_json::from_str(&j).ok())
    }

    pub async fn set<T: Serialize>(&self, key: &str, value: &T, ttl_secs: u64) {
        let Some(pool) = self.pool.as_ref() else { return };
        let Ok(mut conn) = pool.get().await else { return };
        let Ok(json) = serde_json::to_string(value) else { return };
        let _: Result<(), _> = deadpool_redis::redis::cmd("SETEX")
            .arg(key)
            .arg(ttl_secs)
            .arg(json)
            .query_async(&mut conn)
            .await;
    }

    pub async fn delete(&self, key: &str) {
        let Some(pool) = self.pool.as_ref() else { return };
        let Ok(mut conn) = pool.get().await else { return };
        let _: Result<(), _> = deadpool_redis::redis::cmd("DEL")
            .arg(key)
            .query_async(&mut conn)
            .await;
    }
}
