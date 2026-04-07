use clap::{Parser, Subcommand};
use sha2::Digest;
use sqlx::PgPool;
use std::path::PathBuf;
use tracing::{error, info};

#[derive(Parser)]
#[command(name = "hackthecart-migrate")]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    #[arg(long, env = "DATABASE_URL")]
    database_url: String,

    #[arg(long, default_value = "../schema/postgres")]
    migrations_dir: PathBuf,
}

#[derive(Subcommand)]
enum Commands {
    /// Apply all pending migrations
    Up,
    /// Rollback the last migration (stub — requires down migrations)
    Down,
    /// Show migration status
    Status,
    /// Check if migrations would apply cleanly (dry run)
    Check,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    let cli = Cli::parse();

    let pool = PgPool::connect(&cli.database_url).await?;

    sqlx::query(
        r#"CREATE TABLE IF NOT EXISTS schema_migrations (
            version TEXT PRIMARY KEY,
            applied_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            checksum TEXT NOT NULL
        )"#,
    )
    .execute(&pool)
    .await?;

    match cli.command {
        Commands::Up => run_migrations(&pool, &cli.migrations_dir).await?,
        Commands::Down => {
            error!("Rollback not yet supported - requires down migration files");
            std::process::exit(1);
        }
        Commands::Status => show_status(&pool, &cli.migrations_dir).await?,
        Commands::Check => check_migrations(&pool, &cli.migrations_dir).await?,
    }

    Ok(())
}

async fn run_migrations(pool: &PgPool, dir: &std::path::Path) -> anyhow::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().map_or(false, |ext| ext == "sql"))
        .collect();
    entries.sort_by_key(|e| e.file_name());

    for entry in entries {
        let path = entry.path();
        let version = path.file_stem().unwrap().to_string_lossy().to_string();

        let applied: Option<(String,)> =
            sqlx::query_as("SELECT version FROM schema_migrations WHERE version = $1")
                .bind(&version)
                .fetch_optional(pool)
                .await?;

        if applied.is_some() {
            info!("Skipping {}, already applied", version);
            continue;
        }

        info!("Applying {}", version);
        let sql = std::fs::read_to_string(&path)?;
        let checksum = format!("{:x}", sha2::Sha256::digest(sql.as_bytes()));

        let mut tx = pool.begin().await?;
        sqlx::query(&sql).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO schema_migrations (version, checksum) VALUES ($1, $2)")
            .bind(&version)
            .bind(&checksum)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;

        info!("Applied {}", version);
    }

    Ok(())
}

async fn show_status(pool: &PgPool, dir: &std::path::Path) -> anyhow::Result<()> {
    let applied: Vec<(String, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
        "SELECT version, applied_at FROM schema_migrations ORDER BY version",
    )
    .fetch_all(pool)
    .await?;

    println!("Applied migrations:");
    for (v, t) in &applied {
        println!("  [x] {} ({})", v, t);
    }

    let all_files: Vec<_> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().map_or(false, |ext| ext == "sql"))
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();

    println!("\nPending migrations:");
    for f in all_files {
        let v = f.trim_end_matches(".sql");
        if !applied.iter().any(|(av, _)| av == v) {
            println!("  [ ] {}", v);
        }
    }

    Ok(())
}

async fn check_migrations(_pool: &PgPool, _dir: &std::path::Path) -> anyhow::Result<()> {
    info!("Dry-run mode: would apply migrations without committing");
    // TODO: Wrap in transaction + rollback
    Ok(())
}
