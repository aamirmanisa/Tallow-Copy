use sqlx_core::query::query;
use sqlx_core::row::Row;
use uuid::Uuid;
use chrono::Utc;
use std::time::Duration;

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
    // Find scheduled exports that are due: active AND (never run OR last run > 1 hour ago)
    let due = query(
        "SELECT id, user_id, job_id, format FROM scheduled_exports \
         WHERE is_active = true AND (last_run IS NULL OR last_run < now() - interval '1 hour')"
    )
        .fetch_all(&state.pg)
        .await?;

    if due.is_empty() {
        return Ok(());
    }

    tracing::info!("Processing {} due scheduled exports", due.len());

    for row in &due {
        let sched_id: Uuid = row.try_get("id")?;
        let user_id: Uuid = row.try_get("user_id")?;
        let job_id: Uuid = row.try_get("job_id")?;
        let format: String = row.try_get("format")?;

        match process_scheduled_export(state, sched_id, user_id, job_id, &format).await {
            Ok(export_id) => {
                tracing::info!("Scheduled export {sched_id} completed -> export {export_id}");
            }
            Err(e) => {
                tracing::error!("Scheduled export {sched_id} failed: {e}");
            }
        }
    }

    Ok(())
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
