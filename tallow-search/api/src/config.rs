use std::env;

#[derive(Debug, Clone)]
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub sqlite_path: String,
    pub proxy_url: String,
    pub cors_origins: Vec<String>,
    pub auth_secret: String,
    pub meili_url: String,
    pub meili_key: String,
    pub htc_meili_url: String,
    pub htc_meili_key: String,
    pub htc_meili_index: String,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            port: env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(3001),
            database_url: env::var("DATABASE_URL")
                .unwrap_or_else(|_| "postgres://tallow:tallow@localhost:5432/tallow_search".into()),
            sqlite_path: env::var("SQLITE_PATH")
                .unwrap_or_else(|_| "data/cache.db".into()),
            proxy_url: env::var("TALLOW_PROXY")
                .unwrap_or_else(|_| "socks5://127.0.0.1:9050".into()),
            cors_origins: env::var("CORS_ORIGINS")
                .unwrap_or_else(|_| "http://localhost:4322,http://localhost:3000".into())
                .split(',')
                .map(|s| s.trim().to_string())
                .collect(),
            auth_secret: env::var("AUTH_SECRET")
                .unwrap_or_else(|_| "tallow-dev-secret-change-in-production".into()),
            meili_url: env::var("MEILI_URL")
                .unwrap_or_else(|_| "http://127.0.0.1:7700".into()),
            meili_key: env::var("MEILI_KEY")
                .unwrap_or_else(|_| String::new()),
            htc_meili_url: env::var("HTC_MEILI_URL")
                .unwrap_or_else(|_| "http://127.0.0.1:7700".into()),
            htc_meili_key: env::var("HTC_MEILI_KEY")
                .unwrap_or_else(|_| "c299deec78c7b31d3d0db75b5aa25c5c".into()),
            htc_meili_index: env::var("HTC_MEILI_INDEX")
                .unwrap_or_else(|_| "products".into()),
        }
    }
}
