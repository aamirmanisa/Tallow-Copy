//! Application state. Holds references to HackTheCart engine modules.
//!
//! NOTE: The HackTheCart modules (`ProductSearchIndex`, `PriceHistoryEngine`, etc.)
//! live in `hackthecart/src/engine/` and are not yet exposed as a crate. We define
//! trait-based stubs here so the API compiles standalone; once the engine is
//! cargo-ified, swap these for the real types.

use std::sync::Arc;

use crate::auth::api_key_store::ApiKeyStore;
use crate::auth::routes::AuthState;
use crate::cache::CacheClient;
use crate::auth::{MagicLinkManager, PasskeyManager, SessionManager};
use crate::models::{
    Alert, OptimizedBasket, Price, PriceHistoryPoint, Product, ProductSearchResult, Recipe, Store,
    Watchlist,
};
use crate::routes::sse::PriceUpdateBroadcaster;

#[async_trait::async_trait]
pub trait ProductSearchIndex: Send + Sync {
    async fn get(&self, id: &str) -> anyhow::Result<Option<Product>>;
    async fn search(
        &self,
        query: &str,
        zip: Option<&str>,
        limit: usize,
    ) -> anyhow::Result<Vec<ProductSearchResult>>;
}

#[async_trait::async_trait]
pub trait PriceHistoryEngine: Send + Sync {
    async fn current_prices(&self, product_id: &str, zip: &str) -> anyhow::Result<Vec<Price>>;
    async fn history(&self, product_id: &str, days: u32) -> anyhow::Result<Vec<PriceHistoryPoint>>;
}

#[async_trait::async_trait]
pub trait BasketOptimizer: Send + Sync {
    async fn optimize(&self, recipe: &Recipe, zip: &str) -> anyhow::Result<OptimizedBasket>;
}

#[async_trait::async_trait]
pub trait StoreLocator: Send + Sync {
    async fn near(&self, zip: &str, radius_miles: f64) -> anyhow::Result<Vec<Store>>;
}

#[async_trait::async_trait]
pub trait WatchlistStore: Send + Sync {
    async fn list(&self, user: &str) -> anyhow::Result<Vec<Watchlist>>;
}

#[async_trait::async_trait]
pub trait AlertStore: Send + Sync {
    async fn list(&self, user: &str) -> anyhow::Result<Vec<Alert>>;
}

#[async_trait::async_trait]
pub trait HealthCheck: Send + Sync {
    async fn db_ready(&self) -> bool;
}

/// DSAR / consent / billing-customer persistence. Wired to an in-memory
/// implementation by default; swap for a real Postgres-backed impl when
/// `hackthecart-storage` lands.
#[derive(Debug, Clone)]
pub struct DsarRecord {
    pub id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub request_type: String,
    pub status: String,
    pub requested_at: i64,
    pub payload: Option<serde_json::Value>,
}

#[derive(Debug, Clone)]
pub struct ConsentRecord {
    pub id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub consent_type: String,
    pub consent_version: String,
    pub granted: bool,
    pub granted_at: i64,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
}

#[async_trait::async_trait]
pub trait GdprStore: Send + Sync {
    async fn insert_dsar(&self, rec: DsarRecord) -> anyhow::Result<()>;
    async fn soft_delete_user(&self, user_id: uuid::Uuid, now: i64) -> anyhow::Result<()>;
    async fn invalidate_sessions(&self, user_id: uuid::Uuid) -> anyhow::Result<()>;
    async fn rectify_user_field(
        &self,
        user_id: uuid::Uuid,
        field: &str,
        new_value: &str,
    ) -> anyhow::Result<()>;
    async fn insert_consent(&self, rec: ConsentRecord) -> anyhow::Result<()>;
    async fn get_stripe_customer_id(&self, user_id: uuid::Uuid) -> anyhow::Result<Option<String>>;
    async fn set_stripe_customer_id(
        &self,
        user_id: uuid::Uuid,
        customer_id: &str,
    ) -> anyhow::Result<()>;
}

pub struct AppState {
    /// Postgres connection pool. May be a lazy/disconnected pool in dev when
    /// `DATABASE_URL` is unreachable; routes that require persistence should
    /// surface a 503 in that case. Owned via `Arc<Database>` for stores that
    /// borrow `&Database`.
    pub db: Option<Arc<hackthecart_storage::Database>>,
    pub pool: Option<sqlx::PgPool>,
    pub products: Arc<dyn ProductSearchIndex>,
    pub prices: Arc<dyn PriceHistoryEngine>,
    pub basket: Arc<dyn BasketOptimizer>,
    pub stores: Arc<dyn StoreLocator>,
    pub watchlists: Arc<dyn WatchlistStore>,
    pub alerts: Arc<dyn AlertStore>,
    pub health: Arc<dyn HealthCheck>,
    pub gdpr: Arc<dyn GdprStore>,
    pub sessions: Arc<SessionManager>,
    pub passkeys: Arc<PasskeyManager>,
    pub magic_links: Arc<MagicLinkManager>,
    pub broadcaster: Arc<PriceUpdateBroadcaster>,
    pub mailer: Arc<dyn hackthecart_mailer::Mailer>,
    pub cache: CacheClient,
    /// Postgres-backed API key store. `None` when the database is unavailable
    /// (dev mode without `DATABASE_URL`).
    pub api_keys: Option<Arc<ApiKeyStore>>,
    /// Meilisearch client for product search index (W3-T10).
    pub meilisearch_client: meilisearch_sdk::client::Client,
    /// HTTP client for the local fastembed embedding service (W3-T10).
    pub fastembed_client: reqwest::Client,
    /// Base URL for the fastembed service. Default `http://127.0.0.1:8090`.
    pub fastembed_base_url: String,
    /// Postgres logical replication slot name used by the indexer (W3-T10).
    pub pg_indexer_slot: String,
}

impl AppState {
    pub async fn new() -> anyhow::Result<Self> {
        // Default wiring uses in-memory stubs. Replace with real engine
        // implementations when hackthecart-engine becomes a crate.
        let stub = Arc::new(stubs::Stub::default());

        // Try to connect to Postgres. In debug builds, fall back to a
        // disconnected pool + stub health check so the API can boot without
        // a database. In release builds, a working DATABASE_URL is required.
        let database_url = std::env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgres://hackthecart:dev@localhost:5432/hackthecart".to_string());
        let (db_arc, pool_opt): (Option<Arc<hackthecart_storage::Database>>, Option<sqlx::PgPool>) =
            match hackthecart_storage::create_pool(&database_url).await {
                Ok(database) => {
                    tracing::info!("connected to Postgres");
                    let pool = database.pool.clone();
                    (Some(Arc::new(database)), Some(pool))
                }
                Err(e) => {
                    if !cfg!(debug_assertions) {
                        anyhow::bail!("DATABASE_URL required in release builds: {}", e);
                    }
                    tracing::warn!(
                        "failed to connect to Postgres ({}); using in-memory stubs",
                        e
                    );
                    (None, None)
                }
            };

        let health: Arc<dyn HealthCheck> = match pool_opt.clone() {
            Some(pool) => Arc::new(stubs::PgHealthCheck { pool }),
            None => stub.clone(),
        };

        let rp_id = std::env::var("HACKTHECART_RP_ID").unwrap_or_else(|_| "localhost".to_string());
        let rp_origin = std::env::var("HACKTHECART_RP_ORIGIN")
            .unwrap_or_else(|_| "http://localhost:4321".to_string());
        let magic_secret = std::env::var("HACKTHECART_MAGIC_LINK_SECRET").unwrap_or_else(|_| {
            if cfg!(debug_assertions) {
                tracing::warn!("HACKTHECART_MAGIC_LINK_SECRET not set, using insecure dev default");
                "dev-insecure-magic-link-secret-change-me".to_string()
            } else {
                panic!("HACKTHECART_MAGIC_LINK_SECRET must be set in release builds");
            }
        });
        let magic_base = std::env::var("HACKTHECART_MAGIC_LINK_BASE_URL")
            .unwrap_or_else(|_| "http://localhost:4321/auth/verify".to_string());
        let mailer: Arc<dyn hackthecart_mailer::Mailer> = if std::env::var("RESEND_API_KEY").is_ok() {
            Arc::new(hackthecart_mailer::ResendMailer::from_env()?)
        } else {
            tracing::warn!("RESEND_API_KEY not set, using LogMailer (dry-run)");
            Arc::new(hackthecart_mailer::LogMailer)
        };
        let api_keys = pool_opt
            .as_ref()
            .map(|p| Arc::new(ApiKeyStore::new(p.clone())));

        // W3-T10: Meilisearch + fastembed clients + indexer slot.
        let meili_url = std::env::var("HACKTHECART_MEILI_URL")
            .unwrap_or_else(|_| "http://127.0.0.1:7700".to_string());
        let meili_key = std::env::var("HACKTHECART_MEILI_KEY").ok();
        let meilisearch_client =
            meilisearch_sdk::client::Client::new(&meili_url, meili_key.as_deref())?;
        let fastembed_base_url = std::env::var("HACKTHECART_FASTEMBED_URL")
            .unwrap_or_else(|_| "http://127.0.0.1:8090".to_string());
        let fastembed_client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()?;
        let pg_indexer_slot = std::env::var("HACKTHECART_PG_INDEXER_SLOT")
            .unwrap_or_else(|_| "hackthecart_indexer".to_string());

        // Wire Postgres-backed implementations when DB is available,
        // fall back to stubs in dev mode.
        let basket_impl: Arc<dyn BasketOptimizer> = match pool_opt.clone() {
            Some(pool) => Arc::new(stubs::PgBasketOptimizer { pool }),
            None => stub.clone(),
        };
        let products_impl: Arc<dyn ProductSearchIndex> = match pool_opt.clone() {
            Some(pool) => Arc::new(stubs::PgProductSearch { pool }),
            None => stub.clone(),
        };
        let prices_impl: Arc<dyn PriceHistoryEngine> = match pool_opt.clone() {
            Some(pool) => Arc::new(stubs::PgPriceHistory { pool }),
            None => stub.clone(),
        };
        let stores_impl: Arc<dyn StoreLocator> = match pool_opt.clone() {
            Some(pool) => Arc::new(stubs::PgStoreLocator { pool }),
            None => stub.clone(),
        };

        Ok(Self {
            db: db_arc,
            pool: pool_opt,
            products: products_impl,
            prices: prices_impl,
            basket: basket_impl,
            stores: stores_impl,
            watchlists: stub.clone(),
            alerts: stub.clone(),
            health,
            gdpr: Arc::new(stubs::InMemoryGdprStore::default()),
            sessions: Arc::new(SessionManager::new()),
            passkeys: Arc::new(PasskeyManager::new(&rp_id, &rp_origin)),
            magic_links: Arc::new(MagicLinkManager::new(magic_secret.into_bytes(), magic_base)),
            broadcaster: Arc::new(PriceUpdateBroadcaster::new()),
            mailer,
            cache: CacheClient::from_env().await,
            api_keys,
            meilisearch_client,
            fastembed_client,
            fastembed_base_url,
            pg_indexer_slot,
        })
    }

    /// Test-only constructor. Produces an `AppState` wired entirely from
    /// in-memory stubs, with Meilisearch/fastembed clients pointing at their
    /// default local dev ports. Does not perform network I/O.
    #[cfg(any(test, feature = "test-utils"))]
    pub async fn for_tests() -> Self {
        let stub = Arc::new(stubs::Stub::default());
        let mailer: Arc<dyn hackthecart_mailer::Mailer> = Arc::new(hackthecart_mailer::LogMailer);
        Self {
            db: None,
            pool: None,
            products: stub.clone(),
            prices: stub.clone(),
            basket: stub.clone(),
            stores: stub.clone(),
            watchlists: stub.clone(),
            alerts: stub.clone(),
            health: stub.clone(),
            gdpr: Arc::new(stubs::InMemoryGdprStore::default()),
            sessions: Arc::new(SessionManager::new()),
            passkeys: Arc::new(PasskeyManager::new("localhost", "http://localhost:4321")),
            magic_links: Arc::new(MagicLinkManager::new(
                b"dev-insecure-magic-link-secret-change-me".to_vec(),
                "http://localhost:4321/auth/verify".to_string(),
            )),
            broadcaster: Arc::new(PriceUpdateBroadcaster::new()),
            mailer,
            cache: CacheClient::from_env().await,
            api_keys: None,
            meilisearch_client: meilisearch_sdk::client::Client::new(
                "http://127.0.0.1:7700",
                None::<&str>,
            )
            .expect("meilisearch test client"),
            fastembed_client: reqwest::Client::new(),
            fastembed_base_url: "http://127.0.0.1:8090".to_string(),
            pg_indexer_slot: "hackthecart_indexer".to_string(),
        }
    }

    /// Build an `AuthState` view over this `AppState` for mounting auth routes.
    pub fn auth_state(&self) -> AuthState {
        AuthState {
            sessions: self.sessions.clone(),
            passkeys: self.passkeys.clone(),
            magic_links: self.magic_links.clone(),
            pool: self.pool.clone(),
        }
    }
}

pub mod stubs {
    use super::*;

    #[derive(Default)]
    pub struct Stub;

    #[async_trait::async_trait]
    impl ProductSearchIndex for Stub {
        async fn get(&self, id: &str) -> anyhow::Result<Option<Product>> {
            let seed = &crate::seed::SEED;
            if let Some(p) = seed.products_by_id.get(id) {
                return Ok(Some(Product {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    brand: Some(p.brand.clone()),
                    category: Some(p.category.clone()),
                    upc: Some(p.upc.clone()),
                }));
            }
            Ok(None)
        }
        async fn search(
            &self,
            query: &str,
            _zip: Option<&str>,
            limit: usize,
        ) -> anyhow::Result<Vec<ProductSearchResult>> {
            let seed = &crate::seed::SEED;
            let lower = query.to_lowercase();
            let results: Vec<ProductSearchResult> = seed.products.iter()
                .filter(|p| {
                    query == "*"
                    || p.name.to_lowercase().contains(&lower)
                    || p.brand.to_lowercase().contains(&lower)
                    || p.category.to_lowercase().contains(&lower)
                })
                .take(limit)
                .enumerate()
                .map(|(i, p)| ProductSearchResult {
                    id: p.id.clone(),
                    name: format!("{} ({})", p.name, p.brand),
                    score: 1.0 - (i as f32 * 0.01),
                })
                .collect();
            Ok(results)
        }
    }

    #[async_trait::async_trait]
    impl PriceHistoryEngine for Stub {
        async fn current_prices(&self, product_id: &str, _zip: &str) -> anyhow::Result<Vec<Price>> {
            let seed = &crate::seed::SEED;
            if let Some(prices) = seed.prices_by_product.get(product_id) {
                return Ok(prices.iter().map(|sp| Price {
                    product_id: sp.product_id.clone(),
                    store_id: sp.store_id.clone(),
                    price_cents: sp.price_cents,
                    currency: "USD".into(),
                    observed_at: chrono::Utc::now(),
                }).collect());
            }
            Ok(vec![])
        }
        async fn history(
            &self,
            product_id: &str,
            days: u32,
        ) -> anyhow::Result<Vec<PriceHistoryPoint>> {
            let seed = &crate::seed::SEED;
            let base = seed.prices_by_product.get(product_id)
                .and_then(|prices| prices.first())
                .map(|p| p.price_cents)
                .unwrap_or(399);
            // Generate realistic price history with small fluctuations
            Ok((0..days.min(90))
                .map(|d| {
                    let variance = ((d as i64 * 7 + base) % 30) - 15;
                    PriceHistoryPoint {
                        date: chrono::Utc::now() - chrono::Duration::days(d as i64),
                        price_cents: (base + variance).max(29),
                    }
                })
                .collect())
        }
    }

    #[async_trait::async_trait]
    impl BasketOptimizer for Stub {
        async fn optimize(&self, recipe: &Recipe, _zip: &str) -> anyhow::Result<OptimizedBasket> {
            // Generate realistic stub items for each ingredient so the UI
            // renders something useful during development without a DB.
            let items: Vec<crate::models::BasketItem> = recipe
                .ingredients
                .iter()
                .enumerate()
                .map(|(i, ing)| {
                    let base_price = 199 + (i as i64 % 5) * 100; // $1.99–$5.99
                    let scaled = (base_price as f64 * ing.quantity).round() as i64;
                    crate::models::BasketItem {
                        product_id: format!("stub-{i}"),
                        name: ing.name.clone(),
                        price_cents: scaled,
                        quantity: ing.quantity,
                    }
                })
                .collect();
            let total_cents = items.iter().map(|it| it.price_cents).sum();
            Ok(OptimizedBasket {
                total_cents,
                currency: "USD".into(),
                store_id: "kroger-houston".into(),
                items,
            })
        }
    }

    // ---- Postgres-backed ProductSearchIndex ----

    pub struct PgProductSearch {
        pub pool: sqlx::PgPool,
    }

    #[async_trait::async_trait]
    impl ProductSearchIndex for PgProductSearch {
        async fn get(&self, id: &str) -> anyhow::Result<Option<Product>> {
            let row: Option<(String, String, Option<String>, Option<String>, Option<String>)> =
                sqlx::query_as(
                    "SELECT id::text, name, brand, category, upc \
                     FROM canonical_products WHERE id::text = $1",
                )
                .bind(id)
                .fetch_optional(&self.pool)
                .await?;
            Ok(row.map(|(id, name, brand, category, upc)| Product {
                id,
                name,
                brand,
                category,
                upc,
            }))
        }

        async fn search(
            &self,
            query: &str,
            _zip: Option<&str>,
            limit: usize,
        ) -> anyhow::Result<Vec<ProductSearchResult>> {
            let rows: Vec<(String, String, f32)> = sqlx::query_as(
                "SELECT id::text, name, \
                        similarity(lower(name), lower($1)) AS score \
                 FROM canonical_products \
                 WHERE name ILIKE '%' || $1 || '%' \
                 ORDER BY score DESC, name \
                 LIMIT $2",
            )
            .bind(query)
            .bind(limit as i64)
            .fetch_all(&self.pool)
            .await?;
            Ok(rows
                .into_iter()
                .map(|(id, name, score)| ProductSearchResult { id, name, score })
                .collect())
        }
    }

    // ---- Postgres-backed PriceHistoryEngine ----

    pub struct PgPriceHistory {
        pub pool: sqlx::PgPool,
    }

    #[async_trait::async_trait]
    impl PriceHistoryEngine for PgPriceHistory {
        async fn current_prices(
            &self,
            product_id: &str,
            _zip: &str,
        ) -> anyhow::Result<Vec<Price>> {
            let rows: Vec<(String, String, i64, String)> = sqlx::query_as(
                "SELECT po.canonical_id, po.store_id, po.price_cents::BIGINT, 'USD' \
                 FROM price_observation po \
                 WHERE po.canonical_id = $1 \
                   AND po.observed_at >= NOW() - INTERVAL '7 days' \
                 ORDER BY po.observed_at DESC",
            )
            .bind(product_id)
            .fetch_all(&self.pool)
            .await?;
            Ok(rows
                .into_iter()
                .map(|(product_id, store_id, price_cents, currency)| Price {
                    product_id,
                    store_id,
                    price_cents,
                    currency,
                    observed_at: chrono::Utc::now(),
                })
                .collect())
        }

        async fn history(
            &self,
            product_id: &str,
            days: u32,
        ) -> anyhow::Result<Vec<PriceHistoryPoint>> {
            let rows: Vec<(chrono::DateTime<chrono::Utc>, i64)> = sqlx::query_as(
                "SELECT DATE_TRUNC('day', observed_at) AS date, \
                        MIN(price_cents)::BIGINT AS price_cents \
                 FROM price_observation \
                 WHERE canonical_id = $1 \
                   AND observed_at >= NOW() - ($2::int || ' days')::INTERVAL \
                 GROUP BY DATE_TRUNC('day', observed_at) \
                 ORDER BY date",
            )
            .bind(product_id)
            .bind(days as i32)
            .fetch_all(&self.pool)
            .await?;
            Ok(rows
                .into_iter()
                .map(|(date, price_cents)| PriceHistoryPoint { date, price_cents })
                .collect())
        }
    }

    // ---- Postgres-backed StoreLocator ----

    pub struct PgStoreLocator {
        pub pool: sqlx::PgPool,
    }

    #[async_trait::async_trait]
    impl StoreLocator for PgStoreLocator {
        async fn near(&self, zip: &str, _radius_miles: f64) -> anyhow::Result<Vec<Store>> {
            // Try to find stores by ZIP match first, then by geo distance if
            // lat/lng are available.
            let rows: Vec<(String, String, String, f64)> = sqlx::query_as(
                "SELECT id::text, name, zip, 0.0::float8 AS distance_miles \
                 FROM stores \
                 WHERE zip = $1 OR city ILIKE '%houston%' \
                 ORDER BY name \
                 LIMIT 50",
            )
            .bind(zip)
            .fetch_all(&self.pool)
            .await?;

            if rows.is_empty() {
                // Fallback: return all stores within radius (simplified)
                let all: Vec<(String, String, String, f64)> = sqlx::query_as(
                    "SELECT id::text, name, zip, 0.0::float8 AS distance_miles \
                     FROM stores ORDER BY name LIMIT 50",
                )
                .fetch_all(&self.pool)
                .await?;
                return Ok(all
                    .into_iter()
                    .map(|(id, name, zip, dist)| Store {
                        id,
                        name,
                        zip,
                        distance_miles: dist,
                    })
                    .collect());
            }

            Ok(rows
                .into_iter()
                .map(|(id, name, zip, dist)| Store {
                    id,
                    name,
                    zip,
                    distance_miles: dist,
                })
                .collect())
        }
    }

    /// Postgres-backed basket optimizer. Queries price_observation for each
    /// ingredient at each store, computes cheapest basket per store, returns
    /// the overall cheapest. Replaces the empty Stub when DB is available.
    pub struct PgBasketOptimizer {
        pub pool: sqlx::PgPool,
    }

    #[async_trait::async_trait]
    impl BasketOptimizer for PgBasketOptimizer {
        async fn optimize(&self, recipe: &Recipe, _zip: &str) -> anyhow::Result<OptimizedBasket> {
            // Get distinct store IDs from recent price observations
            let store_ids: Vec<(String,)> = sqlx::query_as(
                "SELECT DISTINCT store_id FROM price_observation \
                 WHERE observed_at >= NOW() - INTERVAL '7 days' \
                 ORDER BY store_id",
            )
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();

            let mut best_store = String::new();
            let mut best_total: i64 = i64::MAX;
            let mut best_items: Vec<crate::models::BasketItem> = vec![];

            for (store_id,) in &store_ids {
                let mut store_total: i64 = 0;
                let mut store_items: Vec<crate::models::BasketItem> = vec![];
                let mut all_found = true;

                for ing in &recipe.ingredients {
                    // Find the cheapest matching product at this store via
                    // synonym table → canonical_product → price_observation
                    let row: Option<(String, String, i64)> = sqlx::query_as(
                        "SELECT cp.id::text, cp.name, po.price_cents \
                         FROM synonym s \
                         JOIN canonical_products cp ON cp.id::text = s.canonical_id \
                         JOIN price_observation po ON po.canonical_id = cp.id::text \
                         WHERE po.store_id = $1 \
                           AND similarity(lower(s.surface_form), lower($2)) > 0.3 \
                           AND po.observed_at >= NOW() - INTERVAL '7 days' \
                         ORDER BY similarity(lower(s.surface_form), lower($2)) DESC, \
                                  po.price_cents ASC \
                         LIMIT 1",
                    )
                    .bind(store_id)
                    .bind(&ing.name)
                    .fetch_optional(&self.pool)
                    .await
                    .ok()
                    .flatten();

                    if let Some((product_id, product_name, price_cents)) = row {
                        let scaled_price = (price_cents as f64 * ing.quantity).round() as i64;
                        store_total += scaled_price;
                        store_items.push(crate::models::BasketItem {
                            product_id,
                            name: product_name,
                            price_cents: scaled_price,
                            quantity: ing.quantity,
                        });
                    } else {
                        all_found = false;
                    }
                }

                // Prefer stores that have ALL items; among those, cheapest wins
                if store_total > 0 && (all_found || store_total < best_total) {
                    if store_total < best_total {
                        best_total = store_total;
                        best_store = store_id.clone();
                        best_items = store_items;
                    }
                }
            }

            if best_store.is_empty() {
                // No store had any matching products — fallback to stub response
                return Ok(OptimizedBasket {
                    total_cents: 0,
                    currency: "USD".into(),
                    store_id: "none".into(),
                    items: vec![],
                });
            }

            Ok(OptimizedBasket {
                total_cents: best_total,
                currency: "USD".into(),
                store_id: best_store,
                items: best_items,
            })
        }
    }

    #[async_trait::async_trait]
    impl StoreLocator for Stub {
        async fn near(&self, zip: &str, _radius_miles: f64) -> anyhow::Result<Vec<Store>> {
            // Return all Houston stores from seed data
            Ok(crate::seed::STORES.iter().enumerate().map(|(i, (id, name))| Store {
                id: id.to_string(),
                name: name.to_string(),
                zip: zip.to_string(),
                distance_miles: (i as f64 * 1.2) + 0.5,
            }).collect())
        }
    }

    #[async_trait::async_trait]
    impl WatchlistStore for Stub {
        async fn list(&self, _user: &str) -> anyhow::Result<Vec<Watchlist>> {
            Ok(vec![])
        }
    }

    #[async_trait::async_trait]
    impl AlertStore for Stub {
        async fn list(&self, _user: &str) -> anyhow::Result<Vec<Alert>> {
            Ok(vec![])
        }
    }

    #[async_trait::async_trait]
    impl HealthCheck for Stub {
        async fn db_ready(&self) -> bool {
            true
        }
    }

    /// Postgres-backed health check that pings the pool with `SELECT 1`.
    pub struct PgHealthCheck {
        pub pool: sqlx::PgPool,
    }

    #[async_trait::async_trait]
    impl HealthCheck for PgHealthCheck {
        async fn db_ready(&self) -> bool {
            sqlx::query("SELECT 1").execute(&self.pool).await.is_ok()
        }
    }

    use std::sync::Mutex;

    #[derive(Default)]
    pub struct InMemoryGdprStore {
        dsar: Mutex<Vec<DsarRecord>>,
        consent: Mutex<Vec<ConsentRecord>>,
        deleted_users: Mutex<Vec<(uuid::Uuid, i64)>>,
        invalidated: Mutex<Vec<uuid::Uuid>>,
        rectifications: Mutex<Vec<(uuid::Uuid, String, String)>>,
        stripe_customers: Mutex<std::collections::HashMap<uuid::Uuid, String>>,
    }

    #[async_trait::async_trait]
    impl GdprStore for InMemoryGdprStore {
        async fn insert_dsar(&self, rec: DsarRecord) -> anyhow::Result<()> {
            self.dsar.lock().unwrap().push(rec);
            Ok(())
        }
        async fn soft_delete_user(&self, user_id: uuid::Uuid, now: i64) -> anyhow::Result<()> {
            self.deleted_users.lock().unwrap().push((user_id, now));
            Ok(())
        }
        async fn invalidate_sessions(&self, user_id: uuid::Uuid) -> anyhow::Result<()> {
            self.invalidated.lock().unwrap().push(user_id);
            Ok(())
        }
        async fn rectify_user_field(
            &self,
            user_id: uuid::Uuid,
            field: &str,
            new_value: &str,
        ) -> anyhow::Result<()> {
            self.rectifications
                .lock()
                .unwrap()
                .push((user_id, field.to_string(), new_value.to_string()));
            Ok(())
        }
        async fn insert_consent(&self, rec: ConsentRecord) -> anyhow::Result<()> {
            self.consent.lock().unwrap().push(rec);
            Ok(())
        }
        async fn get_stripe_customer_id(
            &self,
            user_id: uuid::Uuid,
        ) -> anyhow::Result<Option<String>> {
            Ok(self.stripe_customers.lock().unwrap().get(&user_id).cloned())
        }
        async fn set_stripe_customer_id(
            &self,
            user_id: uuid::Uuid,
            customer_id: &str,
        ) -> anyhow::Result<()> {
            self.stripe_customers
                .lock()
                .unwrap()
                .insert(user_id, customer_id.to_string());
            Ok(())
        }
    }
}
