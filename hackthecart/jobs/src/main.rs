#![recursion_limit = "512"]
//! HackTheCart background job runner
//! Runs scheduled tasks: alert dispatch, shrinkflation detection, DSAR processing, etc.

use clap::{Parser, Subcommand};
use tracing::{info, error};

#[derive(Parser)]
#[command(name = "hackthecart-jobs")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Run the scheduler (all jobs)
    Run,
    /// Run specific job once
    Once { job: String },
    /// List available jobs
    List,
}

mod jobs;
use jobs::*;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    let cli = Cli::parse();

    let database_url = std::env::var("DATABASE_URL")?;
    let pool = sqlx::PgPool::connect(&database_url).await?;

    match cli.command {
        Commands::Run => run_scheduler(pool).await?,
        Commands::Once { job } => run_once(pool, &job).await?,
        Commands::List => list_jobs(),
    }

    Ok(())
}

async fn run_scheduler(pool: sqlx::PgPool) -> anyhow::Result<()> {
    use tokio_cron_scheduler::{JobScheduler, Job};

    let sched = JobScheduler::new().await?;

    {
        let p = pool.clone();
        sched.add(Job::new_async("0 */5 * * * *", move |_uuid, _l| {
            let pool = p.clone();
            Box::pin(async move {
                if let Err(e) = dispatch_alerts(&pool).await {
                    error!("dispatch_alerts failed: {}", e);
                }
            })
        })?).await?;
    }

    {
        let p = pool.clone();
        sched.add(Job::new_async("0 0 * * * *", move |_uuid, _l| {
            let pool = p.clone();
            Box::pin(async move {
                if let Err(e) = detect_shrinkflation(&pool).await {
                    error!("detect_shrinkflation failed: {}", e);
                }
            })
        })?).await?;
    }

    {
        let p = pool.clone();
        sched.add(Job::new_async("0 0 6 * * *", move |_uuid, _l| {
            let pool = p.clone();
            Box::pin(async move {
                if let Err(e) = process_dsar_requests(&pool).await {
                    error!("process_dsar_requests failed: {}", e);
                }
            })
        })?).await?;
    }

    {
        let p = pool.clone();
        sched.add(Job::new_async("0 0 2 * * *", move |_uuid, _l| {
            let pool = p.clone();
            Box::pin(async move {
                let _ = sqlx::query("SELECT cleanup_expired_auth()").execute(&pool).await;
            })
        })?).await?;
    }

    {
        let p = pool.clone();
        sched.add(Job::new_async("0 30 * * * *", move |_uuid, _l| {
            let pool = p.clone();
            Box::pin(async move {
                if let Err(e) = hard_delete_expired_deletions(&pool).await {
                    error!("hard_delete_expired_deletions failed: {}", e);
                }
            })
        })?).await?;
    }

    // Every 15 minutes: sync products to Typesense
    {
        let p = pool.clone();
        sched.add(Job::new_async("0 */15 * * * *", move |_uuid, _l| {
            let pool = p.clone();
            Box::pin(async move {
                if let Err(e) = sync_products_to_typesense(&pool).await {
                    error!("typesense sync failed: {}", e);
                }
            })
        })?).await?;
    }

    sched.start().await?;
    info!("hackthecart-jobs scheduler started");

    tokio::signal::ctrl_c().await?;
    info!("Shutting down");
    Ok(())
}

async fn run_once(pool: sqlx::PgPool, job: &str) -> anyhow::Result<()> {
    match job {
        "alerts" => dispatch_alerts(&pool).await?,
        "shrinkflation" => detect_shrinkflation(&pool).await?,
        "dsar" => process_dsar_requests(&pool).await?,
        "cleanup" => { sqlx::query("SELECT cleanup_expired_auth()").execute(&pool).await?; }
        "hard_delete" => hard_delete_expired_deletions(&pool).await?,
        "weekly_digest" => send_weekly_digest(&pool).await?,
        "typesense_sync" => sync_products_to_typesense(&pool).await?,
        _ => anyhow::bail!("unknown job: {}", job),
    }
    Ok(())
}

fn list_jobs() {
    println!("Available jobs:");
    println!("  alerts           - Dispatch pending price alerts (every 5 min)");
    println!("  shrinkflation    - Detect shrinkflation events (hourly)");
    println!("  dsar             - Process GDPR DSAR requests (daily 6am)");
    println!("  cleanup          - Clean up expired auth tokens (daily 2am)");
    println!("  hard_delete      - Hard delete users past 30d grace (hourly)");
    println!("  weekly_digest    - Send weekly digest email (Mondays 6am)");
    println!("  typesense_sync   - Sync canonical products to Typesense (every 15 min)");
}
