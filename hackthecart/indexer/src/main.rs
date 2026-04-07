use anyhow::Result;
use clap::Parser;
use hackthecart_indexer::{batcher, document, replication};
use std::time::Duration;
use tracing::{error, info};

#[derive(Parser, Debug)]
#[command(name = "hackthecart-indexer")]
struct Args {
    #[arg(long, env = "DATABASE_URL")]
    database_url: String,
    #[arg(long, env = "MEILI_URL", default_value = "http://127.0.0.1:7700")]
    meili_url: String,
    #[arg(long, env = "MEILI_KEY", default_value = "")]
    meili_key: String,
    #[arg(long, env = "INDEXER_SLOT", default_value = "hackthecart_indexer")]
    slot: String,
    #[arg(long, default_value_t = 500)]
    batch_size: usize,
    #[arg(long, default_value_t = 10)]
    flush_interval_secs: u64,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt().with_env_filter("info").init();
    let args = Args::parse();
    info!(
        "starting indexer slot={} batch={}",
        args.slot, args.batch_size
    );

    let pool = sqlx::PgPool::connect(&args.database_url).await?;
    let tail = replication::Tail::new(pool.clone(), args.slot.clone());
    tail.ensure_slot().await?;

    let meili = meilisearch_sdk::client::Client::new(&args.meili_url, Some(args.meili_key.as_str()))?;
    let index = meili.index("products");

    let (tx, mut rx) = tokio::sync::mpsc::channel::<Vec<document::ProductDocument>>(64);
    let mut batcher = batcher::Batcher::new(
        args.batch_size,
        Duration::from_secs(args.flush_interval_secs),
        tx,
    );

    let _writer = tokio::spawn(async move {
        while let Some(batch) = rx.recv().await {
            match index
                .add_or_replace(&batch, Some("equivalence_group_id"))
                .await
            {
                Ok(task) => info!("upserted {} docs, task {}", batch.len(), task.task_uid),
                Err(e) => error!("meili upsert failed: {}", e),
            }
        }
    });

    loop {
        let changes = match tail.poll_changes().await {
            Ok(c) => c,
            Err(e) => {
                error!("poll error: {}", e);
                tokio::time::sleep(Duration::from_secs(2)).await;
                continue;
            }
        };
        if changes.is_empty() {
            tokio::time::sleep(Duration::from_millis(500)).await;
            continue;
        }
        let mut latest_ts = None;
        for c in &changes {
            let doc = build_document(&pool, &c.equivalence_group_id)
                .await
                .unwrap_or_else(|_| document::ProductDocument::stub(&c.equivalence_group_id));
            batcher.push(doc).await;
            latest_ts = Some(c.updated_at);
        }
        if let Some(ts) = latest_ts {
            tail.advance_watermark(ts).await.ok();
        }
    }
}

async fn build_document(pool: &sqlx::PgPool, eg_id: &str) -> Result<document::ProductDocument> {
    let row: Option<(String, String, i64, i64, bool)> = sqlx::query_as(
        "SELECT name, category_path, min_price_cents, max_price_cents, snap_eligible
         FROM equivalence_group WHERE equivalence_group_id = $1",
    )
    .bind(eg_id)
    .fetch_optional(pool)
    .await?;
    let mut doc = document::ProductDocument::stub(eg_id);
    if let Some((name, cat, lo, hi, snap)) = row {
        doc.name = name;
        doc.category_path = cat;
        doc.min_price_cents = lo;
        doc.max_price_cents = hi;
        doc.snap_eligible = snap;
    }
    Ok(doc)
}
