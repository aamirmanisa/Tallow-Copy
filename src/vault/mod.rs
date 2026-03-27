//! Tallow Vault — Bitwarden/KeePass-class encrypted password manager.
//!
//! **14 modules across 5 tiers:**
//!
//! Tier 1 — Core Vault:
//!   - `entry` — Entry types (Login, Card, Identity, Note, SSH, API, TOTP)
//!   - `db` — Encrypted database (AES-256-GCM + Argon2id, .twv format)
//!   - `generate` — Password/passphrase/username generator with entropy estimation
//!   - `totp` — TOTP authenticator (RFC 6238, SHA-1/256/512, Steam Guard)
//!
//! Tier 2 — Security & Health:
//!   - `health` — Health reports (weak/reused/exposed passwords, HIBP breach check)
//!
//! Tier 3 — Sharing & Access:
//!   - `share` — Ed25519 encrypted sharing, ephemeral send, Shamir recovery
//!
//! Tier 4 — Integration:
//!   - `import_export` — Bitwarden/KeePass/Chrome/Firefox/LastPass import/export
//!   - `ssh_agent` — SSH agent (Ed25519 key loading, signing, fingerprints)
//!   - `autotype` — Auto-type engine (sequences, window matching, anti-keylogger)
//!
//! Tier 5 — PQC & Enterprise:
//!   - `pqc` — Post-quantum hybrid encryption (ML-KEM-768 + AES-256-GCM)
//!   - `sync` — Encrypted vault sync (BLAKE3 delta detection, conflict resolution)
//!   - `audit` — Compliance audit (GDPR Art.32, NIST 800-63B, PCI-DSS, ISO 27001)

// Tier 1: Core
pub mod entry;
pub mod db;
pub mod generate;
pub mod totp;

// Tier 2: Security
pub mod health;

// Tier 3: Sharing
pub mod share;

// Tier 4: Integration
pub mod import_export;
pub mod ssh_agent;
pub mod autotype;

// Tier 5: PQC & Enterprise
pub mod pqc;
pub mod sync;
pub mod audit;

// Re-exports
pub use entry::*;
pub use db::VaultDatabase;
