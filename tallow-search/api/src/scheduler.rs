use sqlx_core::query::query;
use sqlx_core::row::Row;
use uuid::Uuid;
use chrono::Utc;
use std::time::Duration;
use std::str::FromStr;

use crate::state::AppState;
use crate::routes::export::generate_export_file;

pub fn start(state: AppState) {
    tokio::spawn(async move {
        tracing::info!("Scheduled export runner started (60s interval)");
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            if let Err(e) = run_due_exports(&state).await {
                tracing::error!("Scheduled export error: {e}");
            }
        }
    });
}

async fn run_due_exports(state: &AppState) -> anyhow::Result<()> {
    // Fix 2: Fetch all active scheduled exports with their cron expression + last_run
    let rows = query(
        "SELECT id, user_id, job_id, format, cron_expression, last_run FROM scheduled_exports \
         WHERE is_active = true"
    )
        .fetch_all(&state.pg)
        .await?;

    if rows.is_empty() {
        return Ok(());
    }

    let now = Utc::now();
    let mut due_count = 0;

    for row in &rows {
        let sched_id: Uuid = row.try_get("id")?;
        let user_id: Uuid = row.try_get("user_id")?;
        let job_id: Uuid = row.try_get("job_id")?;
        let format: String = row.try_get("format")?;
        let cron_expr: String = row.try_get("cron_expression").unwrap_or_default();
        let last_run: Option<chrono::DateTime<Utc>> = row.try_get("last_run").ok();

        // Parse cron expression and check if this export is due
        if !is_due(&cron_expr, last_run, now) {
            continue;
        }

        due_count += 1;

        match process_scheduled_export(state, sched_id, user_id, job_id, &format).await {
            Ok(export_id) => {
                tracing::info!("Scheduled export {sched_id} completed -> export {export_id}");
            }
            Err(e) => {
                tracing::error!("Scheduled export {sched_id} failed: {e}");
            }
        }
    }

    if due_count > 0 {
        tracing::info!("Processed {due_count} due scheduled exports");
    }

    Ok(())
}

/// Check if a scheduled export is due based on its cron expression and last run time.
fn is_due(cron_expr: &str, last_run: Option<chrono::DateTime<Utc>>, now: chrono::DateTime<Utc>) -> bool {
    if cron_expr.is_empty() {
        // Fallback: if no cron expression, use the old "1 hour since last run" logic
        return match last_run {
            None => true,
            Some(lr) => now.signed_duration_since(lr).num_seconds() >= 3600,
        };
    }

    let schedule = match cron::Schedule::from_str(cron_expr) {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!("Invalid cron expression \"{cron_expr}\": {e}");
            return false;
        }
    };

    // Determine the reference time: last_run or epoch
    let reference = last_run.unwrap_or_else(|| chrono::DateTime::<Utc>::MIN_UTC);

    // Find the next occurrence after the reference time
    match schedule.after(&reference).next() {
        Some(next_fire) => next_fire <= now,
        None => false,
    }
}

async fn process_scheduled_export(
    state: &AppState,
    sched_id: Uuid,
    user_id: Uuid,
    job_id: Uuid,
    format: &str,
) -> anyhow::Result<Uuid> {
    // Fetch results
    let rows = query("SELECT extracted FROM scrape_results WHERE job_id = $1 AND extracted IS NOT NULL")
        .bind(job_id)
        .fetch_all(&state.pg)
        .await?;

    let records: Vec<serde_json::Value> = rows.iter()
        .filter_map(|r| r.try_get::<serde_json::Value, _>("extracted").ok())
        .collect();

    // Generate file
    let (file_bytes, extension) = generate_export_file(&records, format)?;
    let file_size = file_bytes.len() as i64;
    let timestamp = Utc::now().format("%Y%m%d_%H%M%S");
    let file_name = format!("scheduled_{job_id}_{timestamp}.{extension}");

    std::fs::create_dir_all("data/exports")?;
    let file_path = format!("data/exports/{file_name}");
    std::fs::write(&file_path, &file_bytes)?;

    // Insert export record
    let export_row = query(
        "INSERT INTO exports (job_id, user_id, format, file_path, file_size) VALUES ($1, $2, $3, $4, $5) RETURNING id"
    )
        .bind(job_id)
        .bind(user_id)
        .bind(format)
        .bind(&file_path)
        .bind(file_size)
        .fetch_one(&state.pg)
        .await?;

    let export_id: Uuid = export_row.try_get("id")?;

    // Update last_run
    query("UPDATE scheduled_exports SET last_run = now() WHERE id = $1")
        .bind(sched_id)
        .execute(&state.pg)
        .await?;

    Ok(export_id)
}
