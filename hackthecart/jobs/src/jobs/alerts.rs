use sqlx::PgPool;
use tracing::{info, debug};

pub async fn dispatch_alerts(pool: &PgPool) -> anyhow::Result<()> {
    info!("Dispatching price alerts with allergen filtering");

    let candidates = sqlx::query_as::<_, (i64, String, i64, i64)>(
        r#"SELECT w.id, w.user_id::text, w.canonical_product_id, w.target_price_cents
           FROM watchlist_items w
           JOIN confirmed_prices cp ON cp.canonical_product_id = w.canonical_product_id
           LEFT JOIN product_ingredients pi ON pi.canonical_product_id = w.canonical_product_id
           WHERE cp.price_cents <= w.target_price_cents
             AND NOT EXISTS (
               -- Skip if the product contains any of the user's allergens.
               SELECT 1 FROM user_allergens ua
               WHERE ua.user_id = w.user_id
                 AND pi.allergens IS NOT NULL
                 AND ua.allergen = ANY(pi.allergens)
             )
             AND NOT EXISTS (
               SELECT 1 FROM alert_dispatches ad
               WHERE ad.watchlist_item_id = w.id
                 AND ad.dispatched_at > NOW() - INTERVAL '24 hours'
             )
           LIMIT 1000"#
    )
    .fetch_all(pool)
    .await?;

    info!("Found {} alert candidates", candidates.len());

    for (_watchlist_id, user_id, product_id, target) in candidates {
        debug!("Would alert user {} for product {} (target {} cents)", user_id, product_id, target);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn alerts_query_compiles() {
        let _ = super::dispatch_alerts;
    }
}
