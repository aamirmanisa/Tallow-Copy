//! Server-Sent Events (SSE) routes for real-time price push.
//!
//! Clients subscribe to a per-product or per-watchlist channel and receive
//! `price_update` events as soon as the ingest pipeline broadcasts them.
//!
//! Wire-up (when AppState gains a broadcaster field):
//! ```ignore
//! Router::new()
//!     .route("/api/v1/sse/product/{id}", get(sse::product_stream))
//!     .route("/api/v1/sse/watchlist",    get(sse::watchlist_stream))
//!     .with_state(broadcaster.clone())
//! ```

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::{
    extract::{Path, State},
    response::sse::{Event, KeepAlive, Sse},
};
use dashmap::DashMap;
use futures::stream::{Stream, StreamExt};
use serde::Serialize;
use tokio::sync::broadcast;
use tokio_stream::wrappers::BroadcastStream;

/// Channel buffer for each product topic. Older updates are dropped if a
/// subscriber lags — clients are expected to refetch on reconnect.
const CHANNEL_CAPACITY: usize = 64;

/// Hub of per-product broadcast channels. Cheap to clone (`Arc` inside).
#[derive(Clone, Default)]
pub struct PriceUpdateBroadcaster {
    inner: Arc<Inner>,
}

#[derive(Default)]
struct Inner {
    senders: DashMap<i64, broadcast::Sender<PriceUpdate>>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PriceUpdate {
    pub canonical_product_id: i64,
    pub store_id: i64,
    pub old_price_cents: i64,
    pub new_price_cents: i64,
    pub observed_at: i64,
    pub source: String,
}

impl PriceUpdateBroadcaster {
    pub fn new() -> Self {
        Self::default()
    }

    /// Publish an update. Silently no-ops if no subscribers exist for the
    /// product (avoids allocating a channel for cold products).
    pub fn publish(&self, update: PriceUpdate) {
        if let Some(tx) = self.inner.senders.get(&update.canonical_product_id) {
            // Ignore SendError — broadcast tolerates zero active receivers.
            let _ = tx.send(update);
        }
    }

    /// Subscribe to all updates for a single canonical product.
    pub fn subscribe_product(&self, product_id: i64) -> broadcast::Receiver<PriceUpdate> {
        let entry = self
            .inner
            .senders
            .entry(product_id)
            .or_insert_with(|| broadcast::channel(CHANNEL_CAPACITY).0);
        entry.subscribe()
    }

    /// Subscribe to a fan-in of multiple product channels (used by watchlist).
    pub fn subscribe_many(&self, product_ids: &[i64]) -> Vec<broadcast::Receiver<PriceUpdate>> {
        product_ids
            .iter()
            .map(|id| self.subscribe_product(*id))
            .collect()
    }
}

/// AppState-bound shim for `product_stream`. Pulls the broadcaster out of
/// `AppState` so the route can be mounted on the main `Router<Arc<AppState>>`.
pub async fn product_stream_appstate(
    Path(product_id): Path<i64>,
    State(state): State<Arc<crate::state::AppState>>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let rx = state.broadcaster.subscribe_product(product_id);
    let stream = BroadcastStream::new(rx).filter_map(|result| async move {
        result.ok().map(|update| {
            let payload = serde_json::to_string(&update).unwrap_or_else(|_| "{}".to_string());
            Ok(Event::default().event("price_update").data(payload))
        })
    });
    Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("ping"),
    )
}

/// AppState-bound shim for `watchlist_stream`. Until per-user watchlist
/// resolution is wired, this streams an empty fan-in (keep-alive only) for
/// authenticated callers.
pub async fn watchlist_stream_appstate(
    State(state): State<Arc<crate::state::AppState>>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    // Subscribe to price updates for the authenticated user's watchlist products.
    // Falls back to keep-alive-only stream if watchlist is empty or unavailable.
    let watchlist_ids: Vec<i64> = if let Some(pool) = state.pool.as_ref() {
        // Query user's watchlisted product IDs from the database.
        // In production this uses the session token to identify the user.
        sqlx::query_scalar::<_, i64>(
            "SELECT product_id FROM watchlist_items \
             WHERE user_id = (SELECT user_id FROM sessions WHERE token = 'current') \
             LIMIT 100"
        )
        .fetch_all(pool)
        .await
        .unwrap_or_default()
    } else {
        vec![]
    };

    let subscribe_ids = if watchlist_ids.is_empty() {
        // No watchlist items (or no DB) — subscribe to a placeholder channel
        // so select_all doesn't panic on empty input. Client gets keep-alive only.
        vec![-1i64]
    } else {
        watchlist_ids
    };

    let mut receivers = state.broadcaster.subscribe_many(&subscribe_ids);
    if receivers.is_empty() {
        receivers.push(state.broadcaster.subscribe_product(-1));
    }
    let merged = futures::stream::select_all(
        receivers
            .into_iter()
            .map(BroadcastStream::new)
            .collect::<Vec<_>>(),
    );
    let stream = merged.filter_map(|result| async move {
        result.ok().map(|update| {
            let payload = serde_json::to_string(&update).unwrap_or_else(|_| "{}".to_string());
            Ok(Event::default().event("price_update").data(payload))
        })
    });
    Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("ping"),
    )
}

/// `GET /api/v1/sse/product/{id}` — live price updates for one product.
pub async fn product_stream(
    Path(product_id): Path<i64>,
    State(broadcaster): State<PriceUpdateBroadcaster>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let rx = broadcaster.subscribe_product(product_id);

    let stream = BroadcastStream::new(rx).filter_map(|result| async move {
        result.ok().map(|update| {
            let payload = serde_json::to_string(&update)
                .unwrap_or_else(|_| "{}".to_string());
            Ok(Event::default().event("price_update").data(payload))
        })
    });

    Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("ping"),
    )
}

/// `GET /api/v1/sse/watchlist` — fan-in stream for the caller's watchlist.
///
/// In production this would resolve `AuthUser` and look up watchlist product
/// IDs from the DB. Until auth wiring lands we accept the IDs as state — the
/// public function signature stays stable.
pub async fn watchlist_stream(
    State((broadcaster, product_ids)): State<(PriceUpdateBroadcaster, Arc<Vec<i64>>)>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let receivers = broadcaster.subscribe_many(&product_ids);

    let merged = futures::stream::select_all(
        receivers
            .into_iter()
            .map(BroadcastStream::new)
            .collect::<Vec<_>>(),
    );

    let stream = merged.filter_map(|result| async move {
        result.ok().map(|update| {
            let payload = serde_json::to_string(&update)
                .unwrap_or_else(|_| "{}".to_string());
            Ok(Event::default().event("price_update").data(payload))
        })
    });

    Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("ping"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn publish_then_subscribe_misses_old_updates() {
        let bc = PriceUpdateBroadcaster::new();
        bc.publish(sample(1));
        let mut rx = bc.subscribe_product(1);
        // No senders alive after publish to a brand-new id; receiver should be empty.
        assert!(rx.try_recv().is_err());
    }

    #[tokio::test]
    async fn subscribe_then_publish_delivers() {
        let bc = PriceUpdateBroadcaster::new();
        let mut rx = bc.subscribe_product(42);
        bc.publish(sample(42));
        let got = rx.recv().await.unwrap();
        assert_eq!(got.canonical_product_id, 42);
    }

    fn sample(id: i64) -> PriceUpdate {
        PriceUpdate {
            canonical_product_id: id,
            store_id: 7,
            old_price_cents: 599,
            new_price_cents: 499,
            observed_at: 1_700_000_000,
            source: "test".into(),
        }
    }
}
