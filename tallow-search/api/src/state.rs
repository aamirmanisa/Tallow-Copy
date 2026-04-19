use std::sync::Arc;
use tokio::sync::broadcast;
use sqlx_core::pool::Pool;
use sqlx_postgres::Postgres;
use crate::{config::Config, models::JobProgress};

pub type PgPool = Pool<Postgres>;

#[derive(Clone)]
pub struct AppState {
    pub config: Config,
    pub pg: PgPool,
    pub sqlite: Arc<std::sync::Mutex<rusqlite::Connection>>,
    pub progress_tx: broadcast::Sender<JobProgress>,
}

impl AppState {
    pub async fn new(config: Config) -> anyhow::Result<Self> {
        let pg = PgPool::connect(&config.database_url).await?;
        std::fs::create_dir_all("data")?;
        let sqlite = rusqlite::Connection::open(&config.sqlite_path)?;
        crate::db::sqlite_cache::initialize(&sqlite)?;
        let (progress_tx, _) = broadcast::channel(512);
        Ok(Self { config, pg, sqlite: Arc::new(std::sync::Mutex::new(sqlite)), progress_tx })
    }
}
