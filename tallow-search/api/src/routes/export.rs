use axum::{Router, routing::{post, get}, Json, extract::{State, Path, Extension}};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde::{Deserialize, Serialize};
use sqlx_core::query::query;
use sqlx_core::row::Row;

use uuid::Uuid;
use chrono::{DateTime, Utc};

use tallow::stdlib::docs::{
    ExcelWorkbook, ExcelCell,
    WordDocument,
    PdfDocument,
    PptxPresentation, SlideLayout,
};

use crate::auth::AuthUser;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct ExportRequest {
    pub format: String,
    pub title: Option<String>,
}

#[derive(Serialize)]
pub struct ExportResponse {
    pub id: Uuid,
    pub format: String,
    pub file_size: i64,
    pub file_path: String,
    pub created_at: DateTime<Utc>,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/jobs/{id}/export", post(create_export))
        .route("/exports/{id}/download", get(download_export))
        .route("/exports/recent", get(recent_exports))
}

async fn recent_exports(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
) -> Result<Json<Vec<ExportResponse>>, StatusCode> {
    let rows = query(
        "SELECT id, format, file_size, file_path, created_at
         FROM exports WHERE user_id = $1
         ORDER BY created_at DESC LIMIT 20"
    )
        .bind(user.id)
        .fetch_all(&state.pg)
        .await
        .map_err(|e| { tracing::error!("recent exports: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    let exports: Vec<ExportResponse> = rows.iter().filter_map(|r| {
        Some(ExportResponse {
            id: r.try_get("id").ok()?,
            format: r.try_get("format").ok()?,
            file_size: r.try_get("file_size").unwrap_or(0),
            file_path: r.try_get("file_path").ok()?,
            created_at: r.try_get("created_at").ok()?,
        })
    }).collect();

    Ok(Json(exports))
}

async fn create_export(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(job_id): Path<Uuid>,
    Json(body): Json<ExportRequest>,
) -> Result<Json<ExportResponse>, StatusCode> {
    let fmt = body.format.to_lowercase();
    if !matches!(fmt.as_str(), "csv" | "json" | "xlsx" | "pdf" | "docx" | "pptx") {
        return Err(StatusCode::BAD_REQUEST);
    }

    // Verify job belongs to user
    let job_row = query("SELECT id FROM jobs WHERE id = $1 AND user_id = $2")
        .bind(job_id)
        .bind(user.id)
        .fetch_optional(&state.pg)
        .await
        .map_err(|e| { tracing::error!("export job lookup: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    if job_row.is_none() {
        return Err(StatusCode::NOT_FOUND);
    }

    // Fetch all extracted JSONB from scrape_results
    let rows = query("SELECT extracted FROM scrape_results WHERE job_id = $1 AND extracted IS NOT NULL")
        .bind(job_id)
        .fetch_all(&state.pg)
        .await
        .map_err(|e| { tracing::error!("export fetch results: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    let records: Vec<serde_json::Value> = rows.iter()
        .filter_map(|r| r.try_get::<serde_json::Value, _>("extracted").ok())
        .collect();

    // Generate file
    let (file_bytes, extension) = generate_export_file(&records, &fmt)
        .map_err(|e| { tracing::error!("export generate: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    let file_size = file_bytes.len() as i64;
    let title_slug = body.title.as_deref().unwrap_or("export");
    let title_slug = title_slug.replace(|c: char| !c.is_alphanumeric() && c != '-' && c != '_', "_");
    let file_name = format!("{title_slug}_{job_id}.{extension}");

    // Ensure directory exists
    std::fs::create_dir_all("data/exports").map_err(|e| {
        tracing::error!("create exports dir: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let file_path = format!("data/exports/{file_name}");
    std::fs::write(&file_path, &file_bytes).map_err(|e| {
        tracing::error!("write export file: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    // Insert export record
    let row = query(
        "INSERT INTO exports (job_id, user_id, format, file_path, file_size) VALUES ($1, $2, $3, $4, $5) RETURNING id, created_at"
    )
        .bind(job_id)
        .bind(user.id)
        .bind(&fmt)
        .bind(&file_path)
        .bind(file_size)
        .fetch_one(&state.pg)
        .await
        .map_err(|e| { tracing::error!("insert export: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    let id: Uuid = row.try_get("id").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let created_at: DateTime<Utc> = row.try_get("created_at").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(ExportResponse { id, format: fmt, file_size, file_path, created_at }))
}

async fn download_export(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(export_id): Path<Uuid>,
) -> Result<impl IntoResponse, StatusCode> {
    let row = query("SELECT file_path, format FROM exports WHERE id = $1 AND user_id = $2")
        .bind(export_id)
        .bind(user.id)
        .fetch_optional(&state.pg)
        .await
        .map_err(|e| { tracing::error!("download lookup: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    let row = row.ok_or(StatusCode::NOT_FOUND)?;
    let file_path: String = row.try_get("file_path").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let format: String = row.try_get("format").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let bytes = std::fs::read(&file_path).map_err(|e| {
        tracing::error!("read export file: {e}");
        StatusCode::NOT_FOUND
    })?;

    let file_name = file_path.rsplit('/').next().unwrap_or("export");
    let content_type = match format.as_str() {
        "csv" => "text/csv; charset=utf-8",
        "json" => "application/json",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "pdf" => "application/pdf",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        _ => "application/octet-stream",
    };

    Ok((
        [
            (axum::http::header::CONTENT_TYPE, content_type.to_string()),
            (axum::http::header::CONTENT_DISPOSITION, format!("attachment; filename=\"{file_name}\"")),
        ],
        bytes,
    ))
}

/// Extract headers (field names) from the first JSON object in the records array.
fn extract_headers(records: &[serde_json::Value]) -> Vec<String> {
    if let Some(first) = records.first() {
        if let Some(obj) = first.as_object() {
            return obj.keys().cloned().collect();
        }
    }
    vec!["value".to_string()]
}

/// Get a cell value as a string from a JSON record given a header key.
fn cell_string(record: &serde_json::Value, key: &str) -> String {
    match record.get(key) {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Null) => String::new(),
        Some(v) => v.to_string(),
        None => String::new(),
    }
}

/// Convert all records into string rows using the given headers.
fn records_to_rows(records: &[serde_json::Value], headers: &[String]) -> Vec<Vec<String>> {
    records.iter().map(|rec| {
        headers.iter().map(|h| cell_string(rec, h)).collect()
    }).collect()
}

pub fn generate_export_file(records: &[serde_json::Value], fmt: &str) -> anyhow::Result<(Vec<u8>, &'static str)> {
    match fmt {
        "csv" => {
            let mut buf = Vec::new();
            // UTF-8 BOM
            buf.extend_from_slice(&[0xEF, 0xBB, 0xBF]);

            let headers = extract_headers(records);
            if records.is_empty() {
                return Ok((buf, "csv"));
            }

            let mut wtr = csv::Writer::from_writer(&mut buf);
            wtr.write_record(&headers)?;

            for record in records {
                let row: Vec<String> = if let Some(obj) = record.as_object() {
                    headers.iter().map(|h| {
                        match obj.get(h) {
                            Some(serde_json::Value::String(s)) => s.clone(),
                            Some(serde_json::Value::Null) => String::new(),
                            Some(v) => v.to_string(),
                            None => String::new(),
                        }
                    }).collect()
                } else {
                    vec![record.to_string()]
                };
                wtr.write_record(&row)?;
            }
            wtr.flush()?;
            drop(wtr);
            Ok((buf, "csv"))
        }
        "json" => {
            let json = serde_json::to_vec_pretty(records)?;
            Ok((json, "json"))
        }
        "xlsx" => {
            let headers = extract_headers(records);
            let mut wb = ExcelWorkbook::new();
            let sheet = wb.add_sheet("Export");

            // Header row
            let header_refs: Vec<&str> = headers.iter().map(|s| s.as_str()).collect();
            sheet.add_header(&header_refs);

            // Data rows
            for record in records {
                let cells: Vec<ExcelCell> = headers.iter().map(|h| {
                    match record.get(h) {
                        Some(serde_json::Value::Number(n)) => {
                            if let Some(f) = n.as_f64() {
                                ExcelCell::Number(f)
                            } else {
                                ExcelCell::Text(n.to_string())
                            }
                        }
                        Some(serde_json::Value::Bool(b)) => ExcelCell::Bool(*b),
                        Some(serde_json::Value::Null) => ExcelCell::Empty,
                        Some(serde_json::Value::String(s)) => ExcelCell::Text(s.clone()),
                        Some(v) => ExcelCell::Text(v.to_string()),
                        None => ExcelCell::Empty,
                    }
                }).collect();
                sheet.add_row(cells);
            }

            // Auto-filter on the header row
            if !headers.is_empty() {
                let last_col = tallow::stdlib::docs::col_ref(headers.len() - 1);
                sheet.auto_filter = Some(format!("A1:{}{}", last_col, records.len() + 1));
            }
            sheet.freeze_row = Some(1);

            let bytes = wb.to_bytes().map_err(|e| anyhow::anyhow!("{e}"))?;
            Ok((bytes, "xlsx"))
        }
        "pdf" => {
            let headers = extract_headers(records);
            let rows = records_to_rows(records, &headers);

            let mut doc = PdfDocument::new();
            doc.set_title("Export Report");

            doc.add_heading("Export Report", 1);
            doc.add_paragraph(&format!("{} records exported", records.len()));
            doc.add_spacer(12.0);

            // Results table (limit columns to 6 to fit on page)
            let max_cols = headers.len().min(6);
            let table_headers: Vec<String> = headers[..max_cols].to_vec();
            let table_rows: Vec<Vec<String>> = rows.iter().map(|r| {
                r[..max_cols.min(r.len())].to_vec()
            }).collect();

            doc.add_table(table_headers, table_rows);

            let bytes = doc.to_bytes().map_err(|e| anyhow::anyhow!("{e}"))?;
            Ok((bytes, "pdf"))
        }
        "docx" => {
            let headers = extract_headers(records);
            let rows = records_to_rows(records, &headers);

            let mut doc = WordDocument::new();
            doc.add_heading("Export Report", 1);
            doc.add_paragraph(&format!(
                "Generated on {} -- {} records",
                chrono::Utc::now().format("%Y-%m-%d %H:%M UTC"),
                records.len()
            ));

            // Summary stats
            doc.add_heading("Summary", 2);
            let stat_total = format!("Total records: {}", records.len());
            let stat_fields = format!("Fields: {}", headers.join(", "));
            doc.add_bullet_list(&[stat_total.as_str(), stat_fields.as_str()]);

            // Data table
            doc.add_heading("Data", 2);
            let header_refs: Vec<&str> = headers.iter().map(|s| s.as_str()).collect();
            doc.add_table(&header_refs, &rows);

            let bytes = doc.to_bytes().map_err(|e| anyhow::anyhow!("{e}"))?;
            Ok((bytes, "docx"))
        }
        "pptx" => {
            let headers = extract_headers(records);
            let rows = records_to_rows(records, &headers);

            let mut pres = PptxPresentation::new("Export Report");

            // Title slide
            let title_slide = pres.add_slide(SlideLayout::TitleSlide);
            title_slide.add_title("Export Report");
            title_slide.add_subtitle(&format!("{} records -- {}", records.len(), chrono::Utc::now().format("%Y-%m-%d")));

            // Summary slide
            let summary_slide = pres.add_slide(SlideLayout::TitleContent);
            summary_slide.add_title("Summary");
            summary_slide.add_bullet_list(&[
                format!("Total records: {}", records.len()),
                format!("Fields: {}", headers.join(", ")),
            ]);

            // Data table slide (first 20 rows, max 6 cols to fit)
            let max_cols = headers.len().min(6);
            let max_rows = rows.len().min(20);
            let table_headers: Vec<String> = headers[..max_cols].to_vec();
            let table_rows: Vec<Vec<String>> = rows[..max_rows].iter().map(|r| {
                r[..max_cols.min(r.len())].to_vec()
            }).collect();

            let data_slide = pres.add_slide(SlideLayout::TitleContent);
            data_slide.add_title("Data Preview");
            data_slide.add_table(
                &table_headers,
                &table_rows,
                457_200,      // x: 0.5 inch
                1_600_000,    // y: ~1.75 inch (below title)
                11_277_600,   // width: ~9.25 inches
                4_800_000,    // height: ~5.25 inches
            );

            if rows.len() > 20 {
                let note_slide = pres.add_slide(SlideLayout::TitleContent);
                note_slide.add_title("Note");
                note_slide.add_bullet_list(&[
                    format!("Showing 20 of {} total records", rows.len()),
                    "Download XLSX or CSV for full dataset".to_string(),
                ]);
            }

            let bytes = pres.to_bytes().map_err(|e| anyhow::anyhow!("{e}"))?;
            Ok((bytes, "pptx"))
        }
        _ => anyhow::bail!("unsupported format: {fmt}"),
    }
}
