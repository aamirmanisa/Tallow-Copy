use sqlx_core::query::query;
use crate::state::PgPool;

pub async fn run_migrations(pool: &PgPool) -> anyhow::Result<()> {
    query(
        "CREATE TABLE IF NOT EXISTS users (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            username TEXT UNIQUE NOT NULL,
            token_hash TEXT NOT NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT now()
        )"
    ).execute(pool).await?;

    query(
        "CREATE TABLE IF NOT EXISTS jobs (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            user_id UUID NOT NULL REFERENCES users(id),
            name TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'pending',
            job_type TEXT NOT NULL DEFAULT 'url_list',
            config JSONB NOT NULL DEFAULT '{}',
            total_urls INTEGER NOT NULL DEFAULT 0,
            completed_urls INTEGER NOT NULL DEFAULT 0,
            failed_urls INTEGER NOT NULL DEFAULT 0,
            error TEXT,
            created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
            started_at TIMESTAMPTZ,
            completed_at TIMESTAMPTZ
        )"
    ).execute(pool).await?;

    query(
        "CREATE TABLE IF NOT EXISTS scrape_results (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            job_id UUID NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
            url TEXT NOT NULL,
            status_code INTEGER,
            body_hash TEXT,
            extracted JSONB,
            vendor TEXT,
            proxy_used TEXT,
            latency_ms INTEGER,
            encrypted_data BYTEA,
            level TEXT,
            created_at TIMESTAMPTZ NOT NULL DEFAULT now()
        )"
    ).execute(pool).await?;

    // Add level column if table already exists without it
    let _ = query("ALTER TABLE scrape_results ADD COLUMN IF NOT EXISTS level TEXT")
        .execute(pool).await;

    query(
        "CREATE TABLE IF NOT EXISTS exports (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            job_id UUID NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
            user_id UUID NOT NULL REFERENCES users(id),
            format TEXT NOT NULL,
            file_path TEXT NOT NULL,
            file_size BIGINT,
            created_at TIMESTAMPTZ NOT NULL DEFAULT now()
        )"
    ).execute(pool).await?;

    query(
        "CREATE TABLE IF NOT EXISTS user_proxies (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            url TEXT NOT NULL,
            proxy_type TEXT NOT NULL DEFAULT 'socks5',
            is_active BOOLEAN NOT NULL DEFAULT true,
            created_at TIMESTAMPTZ NOT NULL DEFAULT now()
        )"
    ).execute(pool).await?;

    query(
        "CREATE TABLE IF NOT EXISTS scheduled_exports (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            job_id UUID NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
            format TEXT NOT NULL,
            cron_expression TEXT NOT NULL,
            is_active BOOLEAN NOT NULL DEFAULT true,
            last_run TIMESTAMPTZ,
            created_at TIMESTAMPTZ NOT NULL DEFAULT now()
        )"
    ).execute(pool).await?;

    query(
        "CREATE TABLE IF NOT EXISTS user_settings (
            user_id UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
            webhook_url TEXT,
            webhook_events TEXT[] NOT NULL DEFAULT '{}',
            alert_configs JSONB NOT NULL DEFAULT '[]',
            push_subscription JSONB,
            updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
        )"
    ).execute(pool).await?;

    // Integration columns for Discord / Telegram
    let _ = query("ALTER TABLE user_settings ADD COLUMN IF NOT EXISTS discord_webhook_url TEXT DEFAULT ''")
        .execute(pool).await;
    let _ = query("ALTER TABLE user_settings ADD COLUMN IF NOT EXISTS telegram_bot_token TEXT DEFAULT ''")
        .execute(pool).await;
    let _ = query("ALTER TABLE user_settings ADD COLUMN IF NOT EXISTS telegram_chat_id TEXT DEFAULT ''")
        .execute(pool).await;

    query(
        "CREATE TABLE IF NOT EXISTS price_history (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            product_url TEXT NOT NULL,
            product_title TEXT,
            price_cents INTEGER NOT NULL,
            currency TEXT DEFAULT 'USD',
            store TEXT,
            scraped_at TIMESTAMPTZ NOT NULL DEFAULT now()
        )"
    ).execute(pool).await?;

    query(
        "CREATE TABLE IF NOT EXISTS page_snapshots (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            url TEXT NOT NULL,
            body_hash TEXT NOT NULL,
            extracted_hash TEXT,
            price_cents INTEGER,
            created_at TIMESTAMPTZ NOT NULL DEFAULT now()
        )"
    ).execute(pool).await?;

    query(
        "CREATE TABLE IF NOT EXISTS change_events (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            url TEXT NOT NULL,
            change_type TEXT NOT NULL,
            old_value TEXT,
            new_value TEXT,
            detected_at TIMESTAMPTZ NOT NULL DEFAULT now()
        )"
    ).execute(pool).await?;

    // Indexes
    query("CREATE INDEX IF NOT EXISTS idx_jobs_user_id ON jobs(user_id)").execute(pool).await?;
    query("CREATE INDEX IF NOT EXISTS idx_jobs_status ON jobs(status)").execute(pool).await?;
    query("CREATE INDEX IF NOT EXISTS idx_results_job_id ON scrape_results(job_id)").execute(pool).await?;
    query("CREATE INDEX IF NOT EXISTS idx_exports_job_id ON exports(job_id)").execute(pool).await?;
    query("CREATE INDEX IF NOT EXISTS idx_proxies_user_id ON user_proxies(user_id)").execute(pool).await?;
    query("CREATE INDEX IF NOT EXISTS idx_scheduled_user_id ON scheduled_exports(user_id)").execute(pool).await?;
    query("CREATE INDEX IF NOT EXISTS idx_price_history_url ON price_history(product_url)").execute(pool).await?;
    query("CREATE INDEX IF NOT EXISTS idx_price_history_store ON price_history(store)").execute(pool).await?;
    query("CREATE INDEX IF NOT EXISTS idx_snapshots_url ON page_snapshots(url)").execute(pool).await?;
    query("CREATE INDEX IF NOT EXISTS idx_changes_url ON change_events(url)").execute(pool).await?;

    tracing::info!("Postgres migrations complete");
    Ok(())
}
