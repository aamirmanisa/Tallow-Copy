use std::env;

#[derive(Debug, Clone)]
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub sqlite_path: String,
    pub proxy_url: String,
    pub cors_origins: Vec<String>,
    pub auth_secret: String,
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
        }
    }
}
