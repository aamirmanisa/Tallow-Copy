//! Per-endpoint rate limiting via tower-governor.
//!
//! Use `governor_layer(burst, per_second)` to attach to a router branch:
//!
//! ```ignore
//! Router::new().route("/x", get(h)).layer(governor_layer(20, 10));
//! ```

use std::sync::Arc;

use tower_governor::governor::GovernorConfigBuilder;
use tower_governor::key_extractor::PeerIpKeyExtractor;
use tower_governor::GovernorLayer;

pub fn governor_layer(
    burst: u32,
    per_second: u64,
) -> GovernorLayer<PeerIpKeyExtractor, governor::middleware::NoOpMiddleware> {
    let cfg = Arc::new(
        GovernorConfigBuilder::default()
            .per_second(per_second)
            .burst_size(burst)
            .finish()
            .expect("valid governor config"),
    );
    GovernorLayer { config: cfg }
}
