//! Authentication module: sessions, passkeys, magic links, API keys.
//!
//! Lucia-style stateful sessions backed by Postgres, with WebAuthn passkeys
//! as the primary credential, magic links as a fallback, and API keys for B2B.

pub mod api_keys;
pub mod api_key_store;
pub mod magic_links;
pub mod passkeys;
pub mod routes;
pub mod sessions;

pub use api_keys::ApiKey;
pub use magic_links::{MagicLinkError, MagicLinkManager};
pub use passkeys::{PasskeyManager, UserCredential};
pub use sessions::{Session, SessionManager};
