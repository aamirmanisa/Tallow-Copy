//! HackTheCart storage layer - Postgres-backed implementations of all data access traits
//!
//! Replaces the in-memory stubs in hackthecart-api::state::stubs

pub mod error;
pub mod pool;
pub mod products;
pub mod prices;
pub mod stores;
pub mod watchlists;
pub mod sessions;
pub mod users;
pub mod consent;
pub mod dsar;
pub mod stripe_events;
pub mod receipts;

pub use error::{Result, StorageError};
pub use pool::{create_pool, Database};
pub use products::{ProductRow, ProductStore};
pub use prices::PriceStore;
pub use sessions::SessionStore;
pub use users::UserStore;
pub use consent::ConsentLogStore;
pub use dsar::DsarRequestStore;
pub use stripe_events::StripeEventStore;
pub use receipts::ReceiptStore;
pub use stores::StoreStore;
pub use watchlists::WatchlistStore;
