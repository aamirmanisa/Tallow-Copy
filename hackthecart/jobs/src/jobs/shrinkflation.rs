use sqlx::PgPool;
use tracing::info;

pub async fn detect_shrinkflation(pool: &PgPool) -> anyhow::Result<()> {
    info!("Running shrinkflation detection");

    let _ = sqlx::query(
        r#"WITH size_changes AS (
            SELECT canonical_product_id,
                   MIN(size_value) as min_size,
                   MAX(size_value) as max_size,
                   array_agg(DISTINCT size_unit) as units
            FROM product_size_observations
            WHERE observed_at > NOW() - INTERVAL '90 days'
            GROUP BY canonical_product_id
            HAVING MAX(size_value) > MIN(size_value) * 1.02
        )
        SELECT canonical_product_id FROM size_changes"#
    )
    .execute(pool)
    .await;

    Ok(())
}
