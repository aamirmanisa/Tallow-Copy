//! Receipt upload, retrieval, and listing endpoints (F22).
//!
//! The handler accepts a multipart image upload, persists the bytes to local
//! disk (dev) — production should swap for R2/S3 — and inserts a `receipts`
//! row in `processing` state. Real OCR (Tesseract / Donut via `hackthecart-ocr`) is
//! intended to run as a background job; we kick off a tokio task placeholder
//! and return the receipt id immediately.

use std::path::{Path as FsPath, PathBuf};
use std::sync::{Arc, OnceLock};

use axum::{
    extract::{Multipart, Path, State},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/receipts", post(upload_receipt))
        .route("/receipts/{id}", get(get_receipt))
        .route("/receipts", get(list_receipts))
}

fn pool(state: &AppState) -> ApiResult<&sqlx::PgPool> {
    state
        .pool
        .as_ref()
        .ok_or_else(|| ApiError::Internal(anyhow::anyhow!("database unavailable")))
}

#[utoipa::path(
    post,
    path = "/api/v1/receipts",
    tag = "receipts",
    responses((status = 200, description = "Receipt accepted for processing", body = UploadResponse))
)]
pub async fn upload_receipt(
    auth_user: AuthUser,
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> ApiResult<Json<UploadResponse>> {
    let mut image_data: Option<Vec<u8>> = None;
    let mut store_hint: Option<String> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::BadRequest(e.to_string()))?
    {
        let name = field.name().unwrap_or("").to_string();
        match name.as_str() {
            "image" => {
                image_data = Some(
                    field
                        .bytes()
                        .await
                        .map_err(|e| ApiError::BadRequest(e.to_string()))?
                        .to_vec(),
                );
            }
            "store_hint" => {
                store_hint = Some(
                    field
                        .text()
                        .await
                        .map_err(|e| ApiError::BadRequest(e.to_string()))?,
                );
            }
            _ => {}
        }
    }

    let image = image_data.ok_or_else(|| ApiError::BadRequest("missing image".into()))?;
    let receipt_id = Uuid::new_v4();

    // Persist image bytes. Dev: local /tmp; prod should swap for R2/S3.
    let dir = "/tmp/hackthecart_receipts";
    let image_path = format!("{}/{}.jpg", dir, receipt_id);
    std::fs::create_dir_all(dir).ok();
    std::fs::write(&image_path, &image)
        .map_err(|e| ApiError::Internal(anyhow::Error::from(e)))?;
    let image_url = format!("file://{}", image_path);

    let pg = pool(&state)?;
    sqlx::query(
        r#"INSERT INTO receipts (id, user_id, store_name, raw_text, image_url, ocr_confidence, uploaded_at)
           VALUES ($1, $2, $3, '', $4, 0.0, NOW())"#,
    )
    .bind(receipt_id)
    .bind(auth_user.0)
    .bind(store_hint.as_deref())
    .bind(&image_url)
    .execute(pg)
    .await
    .map_err(|e| ApiError::Internal(anyhow::Error::from(e)))?;

    // Schedule OCR job. Real OCR runs RapidOCR (PaddleOCR ONNX) in-process,
    // then parses via hackthecart-ocr::ReceiptParser and writes structured rows.
    let pool_clone = pg.clone();
    let image_path_clone = image_path.clone();
    tokio::spawn(async move {
        if let Err(e) =
            process_receipt_ocr(receipt_id, &image_path_clone, pool_clone).await
        {
            tracing::error!(%receipt_id, error = %e, "receipt OCR failed");
        }
    });

    Ok(Json(UploadResponse {
        receipt_id: receipt_id.to_string(),
        status: "processing".into(),
        message: "Receipt uploaded. Processing OCR in background.".into(),
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/receipts/{id}",
    tag = "receipts",
    responses((status = 200, description = "Receipt details", body = ReceiptDetails))
)]
pub async fn get_receipt(
    auth_user: AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<ReceiptDetails>> {
    let receipt_uuid =
        Uuid::parse_str(&id).map_err(|_| ApiError::BadRequest("invalid receipt id".into()))?;

    let pg = pool(&state)?;

    let row: Option<(Uuid, Option<String>, Option<String>, Option<i64>, bool)> = sqlx::query_as(
        r#"SELECT id,
                  store_name,
                  transaction_date::text,
                  total_cents,
                  processed_at IS NOT NULL AS processed
             FROM receipts
            WHERE id = $1 AND user_id = $2"#,
    )
    .bind(receipt_uuid)
    .bind(auth_user.0)
    .fetch_optional(pg)
    .await
    .map_err(|e| ApiError::Internal(anyhow::Error::from(e)))?;

    let row = row.ok_or_else(|| ApiError::NotFound("receipt".into()))?;

    let items: Vec<(String, Option<i64>, Option<i64>)> = sqlx::query_as(
        r#"SELECT item_name, total_price_cents, canonical_product_id
             FROM receipt_items
            WHERE receipt_id = $1
            ORDER BY position"#,
    )
    .bind(receipt_uuid)
    .fetch_all(pg)
    .await
    .map_err(|e| ApiError::Internal(anyhow::Error::from(e)))?;

    Ok(Json(ReceiptDetails {
        id: row.0.to_string(),
        store_name: row.1,
        transaction_date: row.2,
        total_cents: row.3.unwrap_or(0),
        processed: row.4,
        items: items
            .into_iter()
            .map(|(name, price, canonical)| ReceiptItemSummary {
                name,
                price_cents: price.unwrap_or(0),
                canonical_product_id: canonical,
            })
            .collect(),
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/receipts",
    tag = "receipts",
    responses((status = 200, description = "List of receipts", body = [ReceiptSummary]))
)]
pub async fn list_receipts(
    auth_user: AuthUser,
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<Vec<ReceiptSummary>>> {
    let pg = pool(&state)?;
    let rows: Vec<(Uuid, Option<String>, Option<String>, Option<i64>, String)> = sqlx::query_as(
        r#"SELECT id,
                  store_name,
                  transaction_date::text,
                  total_cents,
                  uploaded_at::text
             FROM receipts
            WHERE user_id = $1
            ORDER BY uploaded_at DESC
            LIMIT 200"#,
    )
    .bind(auth_user.0)
    .fetch_all(pg)
    .await
    .map_err(|e| ApiError::Internal(anyhow::Error::from(e)))?;

    Ok(Json(
        rows.into_iter()
            .map(|(id, store_name, transaction_date, total_cents, uploaded_at)| ReceiptSummary {
                id: id.to_string(),
                store_name,
                transaction_date,
                total_cents: total_cents.unwrap_or(0),
                uploaded_at,
            })
            .collect(),
    ))
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct UploadResponse {
    pub receipt_id: String,
    pub status: String,
    pub message: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ReceiptDetails {
    pub id: String,
    pub store_name: Option<String>,
    pub transaction_date: Option<String>,
    pub total_cents: i64,
    pub items: Vec<ReceiptItemSummary>,
    pub processed: bool,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ReceiptItemSummary {
    pub name: String,
    pub price_cents: i64,
    pub canonical_product_id: Option<i64>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ReceiptSummary {
    pub id: String,
    pub store_name: Option<String>,
    pub transaction_date: Option<String>,
    pub total_cents: i64,
    pub uploaded_at: String,
}

// ---------------------------------------------------------------------------
// OCR background processing
// ---------------------------------------------------------------------------

/// Process-wide cached RapidOCR engine. Models load once on first use.
static OCR_ENGINE: OnceLock<Arc<hackthecart_ocr::RapidOcr>> = OnceLock::new();

fn models_dir() -> PathBuf {
    PathBuf::from(
        std::env::var("HACKTHECART_OCR_MODELS_DIR").unwrap_or_else(|_| "/opt/hackthecart/models".into()),
    )
}

fn get_or_init_ocr() -> anyhow::Result<Arc<hackthecart_ocr::RapidOcr>> {
    if let Some(eng) = OCR_ENGINE.get() {
        return Ok(eng.clone());
    }
    let dir = models_dir();
    let engine = hackthecart_ocr::RapidOcr::from_default_models(&dir)?;
    let arc = Arc::new(engine);
    let _ = OCR_ENGINE.set(arc.clone());
    Ok(OCR_ENGINE.get().cloned().unwrap_or(arc))
}

async fn process_receipt_ocr(
    receipt_id: Uuid,
    image_path: &str,
    pool: sqlx::PgPool,
) -> anyhow::Result<()> {
    let image_path_owned = image_path.to_string();
    let receipt_for_blocking = receipt_id;

    // OCR is CPU-bound: run on a blocking thread.
    let (raw_text, confidence, parsed) = tokio::task::spawn_blocking(move || -> anyhow::Result<_> {
        let ocr = get_or_init_ocr()?;
        let image = image::open(FsPath::new(&image_path_owned))?;
        let (raw_text, confidence) = ocr.recognize_to_text(&image)?;
        tracing::info!(
            %receipt_for_blocking,
            chars = raw_text.len(),
            confidence,
            "receipt OCR complete"
        );
        let parsed = hackthecart_ocr::ReceiptParser::from_text(&raw_text);
        Ok((raw_text, confidence, parsed))
    })
    .await??;

    sqlx::query(
        r#"UPDATE receipts
              SET raw_text       = $1,
                  ocr_confidence = $2,
                  processed_at   = NOW(),
                  store_name     = COALESCE(store_name, $3),
                  subtotal_cents = $4,
                  tax_cents      = $5,
                  total_cents    = $6
            WHERE id = $7"#,
    )
    .bind(&raw_text)
    .bind(confidence as f64)
    .bind(parsed.store_name.as_ref())
    .bind(parsed.subtotal_cents)
    .bind(parsed.tax_cents)
    .bind(parsed.total_cents)
    .bind(receipt_id)
    .execute(&pool)
    .await?;

    for (i, item) in parsed.items.iter().enumerate() {
        sqlx::query(
            r#"INSERT INTO receipt_items
                 (receipt_id, raw_line, item_name, quantity, unit_price_cents,
                  total_price_cents, sku_or_upc, department, position)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)"#,
        )
        .bind(receipt_id)
        .bind(&item.raw_line)
        .bind(&item.item_name)
        .bind(item.quantity)
        .bind(item.unit_price_cents)
        .bind(item.total_price_cents)
        .bind(item.sku_or_upc.as_ref())
        .bind(item.department.as_ref())
        .bind(i as i32)
        .execute(&pool)
        .await?;
    }

    tracing::info!(
        %receipt_id,
        items = parsed.items.len(),
        total_cents = parsed.total_cents.unwrap_or(0),
        "receipt parsed and persisted"
    );

    Ok(())
}
