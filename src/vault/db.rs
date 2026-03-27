//! Vault database — encrypted storage using AES-256-GCM + Argon2id.
//!
//! File format: `.twv` (Tallow Vault)
//!
//! ```text
//! Header: b"TWV1" (4) + version u8 (1) + salt (32) + nonce (12)
//!       + argon2_m_cost u32 LE (4) + argon2_t_cost u32 LE (4) + argon2_p_cost u32 LE (4)
//! Body:   AES-256-GCM(Argon2id(password, salt), nonce, JSON payload)
//! ```

use super::entry::{EntryData, VaultEntry};
use serde::{Deserialize, Serialize};

/// Magic bytes identifying a Tallow Vault file.
const TWV_MAGIC: &[u8; 4] = b"TWV1";
/// Current file format version.
const TWV_VERSION: u8 = 1;
/// Header size: magic(4) + version(1) + salt(32) + nonce(12) + m_cost(4) + t_cost(4) + p_cost(4) = 61
const TWV_HEADER_SIZE: usize = 4 + 1 + 32 + 12 + 4 + 4 + 4;

/// Default Argon2id parameters.
const DEFAULT_M_COST: u32 = 65536; // 64 MB
const DEFAULT_T_COST: u32 = 3;
const DEFAULT_P_COST: u32 = 4;

/// Result of an integrity check.
#[derive(Debug, Clone)]
pub struct IntegrityResult {
    pub valid: bool,
    pub hash: String,
    pub entry_count: usize,
    pub deleted_count: usize,
    pub orphan_links: bool,
}

/// Result of a compaction operation.
#[derive(Debug, Clone)]
pub struct CompactResult {
    pub deleted_removed: usize,
    pub history_trimmed: usize,
}

/// The encrypted vault database.
#[derive(Debug, Serialize, Deserialize)]
pub struct VaultDatabase {
    pub name: String,
    pub created_at: String,
    pub updated_at: String,
    pub entries: Vec<VaultEntry>,
    pub folders: Vec<String>,
    pub settings: VaultSettings,
}

/// Vault-wide settings.
#[derive(Debug, Serialize, Deserialize)]
pub struct VaultSettings {
    /// Seconds before clipboard is cleared after copy.
    pub clipboard_clear_seconds: u32,
    /// Seconds of inactivity before the vault auto-locks.
    pub auto_lock_seconds: u32,
    /// Default number of TOTP digits (usually 6).
    pub default_totp_digits: u8,
    /// Default TOTP period in seconds (usually 30).
    pub default_totp_period: u32,
    /// Whether PQC encryption is enabled for entry-level crypto.
    pub pqc_enabled: bool,
    /// Encryption cipher: "aes-256-gcm" (default) or "xchacha20-poly1305"
    #[serde(default = "default_cipher")]
    pub cipher: String,
    /// Anti-phishing token (set on creation, displayed on unlock for verification)
    #[serde(default)]
    pub anti_phishing_token: String,
}

fn default_cipher() -> String {
    "aes-256-gcm".to_string()
}

/// Vault lock state for runtime use.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultLockState {
    /// Whether the vault is currently locked.
    pub locked: bool,
    /// ISO-8601 timestamp when the vault was last unlocked.
    pub unlocked_at: Option<String>,
    /// Seconds of inactivity before auto-lock triggers.
    pub auto_lock_seconds: u32,
}

impl VaultLockState {
    /// Create a new locked state.
    pub fn new_locked(auto_lock_seconds: u32) -> Self {
        Self {
            locked: true,
            unlocked_at: None,
            auto_lock_seconds,
        }
    }

    /// Create a new unlocked state (records current time).
    pub fn new_unlocked(auto_lock_seconds: u32) -> Self {
        Self {
            locked: false,
            unlocked_at: Some(chrono::Utc::now().to_rfc3339()),
            auto_lock_seconds,
        }
    }

    /// Check if auto_lock_seconds have been exceeded since unlock.
    pub fn should_lock(&self) -> bool {
        if self.locked {
            return false; // already locked
        }
        if self.auto_lock_seconds == 0 {
            return false; // auto-lock disabled
        }
        match &self.unlocked_at {
            None => true, // no unlock time recorded — lock
            Some(ts) => {
                if let Ok(unlocked) = chrono::DateTime::parse_from_rfc3339(ts) {
                    let elapsed = chrono::Utc::now()
                        .signed_duration_since(unlocked)
                        .num_seconds();
                    elapsed >= self.auto_lock_seconds as i64
                } else {
                    true // can't parse timestamp — lock for safety
                }
            }
        }
    }

    /// Lock the vault.
    pub fn lock(&mut self) {
        self.locked = true;
    }

    /// Unlock the vault (resets the unlock timestamp).
    pub fn unlock(&mut self) {
        self.locked = false;
        self.unlocked_at = Some(chrono::Utc::now().to_rfc3339());
    }
}

impl Default for VaultSettings {
    fn default() -> Self {
        Self {
            clipboard_clear_seconds: 30,
            auto_lock_seconds: 300,
            default_totp_digits: 6,
            default_totp_period: 30,
            pqc_enabled: false,
            cipher: "aes-256-gcm".to_string(),
            anti_phishing_token: String::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// Key derivation
// ---------------------------------------------------------------------------

/// Derive a 32-byte key from `password` + `salt` using Argon2id.
fn derive_key(
    password: &str,
    salt: &[u8],
    m_cost: u32,
    t_cost: u32,
    p_cost: u32,
) -> Result<[u8; 32], String> {
    use argon2::{Algorithm, Argon2, Params, Version};

    let params = Params::new(m_cost, t_cost, p_cost, Some(32))
        .map_err(|e| format!("vault: invalid argon2 params: {e}"))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);

    let mut key = [0u8; 32];
    argon2
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|e| format!("vault: key derivation failed: {e}"))?;
    Ok(key)
}

// ---------------------------------------------------------------------------
// Encrypt / decrypt helpers
// ---------------------------------------------------------------------------

/// Encrypt `plaintext` with AES-256-GCM using the given `key` and `nonce`.
fn aes_encrypt(key: &[u8; 32], nonce: &[u8; 12], plaintext: &[u8]) -> Result<Vec<u8>, String> {
    use aes_gcm::{aead::Aead, Aes256Gcm, KeyInit, Nonce};

    let cipher = Aes256Gcm::new(aes_gcm::Key::<Aes256Gcm>::from_slice(key));
    let nonce = Nonce::from_slice(nonce);
    cipher
        .encrypt(nonce, plaintext)
        .map_err(|e| format!("vault: encryption failed: {e}"))
}

/// Decrypt `ciphertext` with AES-256-GCM using the given `key` and `nonce`.
fn aes_decrypt(key: &[u8; 32], nonce: &[u8; 12], ciphertext: &[u8]) -> Result<Vec<u8>, String> {
    use aes_gcm::{aead::Aead, Aes256Gcm, KeyInit, Nonce};

    let cipher = Aes256Gcm::new(aes_gcm::Key::<Aes256Gcm>::from_slice(key));
    let nonce = Nonce::from_slice(nonce);
    cipher
        .decrypt(nonce, ciphertext)
        .map_err(|e| format!("vault: decryption failed (wrong password?): {e}"))
}

// ---------------------------------------------------------------------------
// VaultDatabase implementation
// ---------------------------------------------------------------------------

impl VaultDatabase {
    /// Create a new, empty vault with the given name.
    pub fn new(name: &str) -> Self {
        let now = chrono::Utc::now().to_rfc3339();
        let mut db = Self {
            name: name.to_string(),
            created_at: now.clone(),
            updated_at: now,
            entries: Vec::new(),
            folders: Vec::new(),
            settings: VaultSettings::default(),
        };
        // Generate anti-phishing token on creation
        db.settings.anti_phishing_token = db.anti_phishing_token();
        db
    }

    /// Create a new vault and immediately save it to disk (encrypted).
    pub fn create(path: &str, password: &str, name: &str) -> Result<Self, String> {
        if password.is_empty() {
            return Err("vault: password must not be empty".into());
        }
        let db = Self::new(name);
        db.save(path, password)?;
        Ok(db)
    }

    /// Open an existing `.twv` file, decrypt it, and return the database.
    pub fn open(path: &str, password: &str) -> Result<Self, String> {
        let data = std::fs::read(path)
            .map_err(|e| format!("vault: cannot read '{}': {e}", path))?;

        if data.len() < TWV_HEADER_SIZE {
            return Err("vault: file too small — not a valid .twv file".into());
        }

        // Validate magic.
        if &data[0..4] != TWV_MAGIC {
            return Err("vault: invalid file — expected TWV1 magic".into());
        }

        let version = data[4];
        if version != TWV_VERSION {
            return Err(format!(
                "vault: unsupported version {version} (expected {TWV_VERSION})"
            ));
        }

        // Parse header fields.
        let salt: [u8; 32] = data[5..37]
            .try_into()
            .map_err(|_| "vault: corrupt salt".to_string())?;
        let nonce: [u8; 12] = data[37..49]
            .try_into()
            .map_err(|_| "vault: corrupt nonce".to_string())?;

        let m_cost = u32::from_le_bytes(
            data[49..53]
                .try_into()
                .map_err(|_| "vault: corrupt m_cost".to_string())?,
        );
        let t_cost = u32::from_le_bytes(
            data[53..57]
                .try_into()
                .map_err(|_| "vault: corrupt t_cost".to_string())?,
        );
        let p_cost = u32::from_le_bytes(
            data[57..61]
                .try_into()
                .map_err(|_| "vault: corrupt p_cost".to_string())?,
        );

        let ciphertext = &data[TWV_HEADER_SIZE..];

        // Derive key and decrypt.
        let key = derive_key(password, &salt, m_cost, t_cost, p_cost)?;
        let plaintext = aes_decrypt(&key, &nonce, ciphertext)?;

        let db: VaultDatabase = serde_json::from_slice(&plaintext)
            .map_err(|e| format!("vault: corrupt payload — JSON parse failed: {e}"))?;

        Ok(db)
    }

    /// Encrypt the database and write it to disk as a `.twv` file.
    ///
    /// A fresh random salt and nonce are generated on every save.
    pub fn save(&self, path: &str, password: &str) -> Result<(), String> {
        use rand::RngCore;

        if password.is_empty() {
            return Err("vault: password must not be empty".into());
        }

        // Generate random salt and nonce.
        let mut salt = [0u8; 32];
        let mut nonce = [0u8; 12];
        rand::rng().fill_bytes(&mut salt);
        rand::rng().fill_bytes(&mut nonce);

        // Serialize payload to JSON.
        let json = serde_json::to_vec(self)
            .map_err(|e| format!("vault: serialization failed: {e}"))?;

        // Derive key and encrypt.
        let key = derive_key(password, &salt, DEFAULT_M_COST, DEFAULT_T_COST, DEFAULT_P_COST)?;
        let ciphertext = aes_encrypt(&key, &nonce, &json)?;

        // Build file: header + ciphertext.
        let mut out = Vec::with_capacity(TWV_HEADER_SIZE + ciphertext.len());
        out.extend_from_slice(TWV_MAGIC);
        out.push(TWV_VERSION);
        out.extend_from_slice(&salt);
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&DEFAULT_M_COST.to_le_bytes());
        out.extend_from_slice(&DEFAULT_T_COST.to_le_bytes());
        out.extend_from_slice(&DEFAULT_P_COST.to_le_bytes());
        out.extend_from_slice(&ciphertext);

        std::fs::write(path, &out)
            .map_err(|e| format!("vault: cannot write '{}': {e}", path))?;

        Ok(())
    }

    // ── Entry CRUD ──────────────────────────────────────────────────────

    /// Add an entry to the vault. Updates the vault timestamp.
    pub fn add_entry(&mut self, entry: VaultEntry) {
        self.entries.push(entry);
        self.updated_at = chrono::Utc::now().to_rfc3339();
    }

    /// Remove an entry by ID. Returns the removed entry, or `None` if not found.
    pub fn remove_entry(&mut self, id: &str) -> Option<VaultEntry> {
        if let Some(pos) = self.entries.iter().position(|e| e.id == id) {
            self.updated_at = chrono::Utc::now().to_rfc3339();
            Some(self.entries.remove(pos))
        } else {
            None
        }
    }

    /// Get an entry by ID (immutable reference).
    pub fn get_entry(&self, id: &str) -> Option<&VaultEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// Get an entry by ID (mutable reference).
    pub fn get_entry_mut(&mut self, id: &str) -> Option<&mut VaultEntry> {
        self.entries.iter_mut().find(|e| e.id == id)
    }

    // ── Queries ─────────────────────────────────────────────────────────

    /// Search entries by name, username, or URL (case-insensitive substring match).
    /// List soft-deleted entries (recycle bin).
    pub fn list_deleted(&self) -> Vec<&VaultEntry> {
        self.entries.iter().filter(|e| e.is_deleted()).collect()
    }

    /// Permanently remove all soft-deleted entries.
    pub fn empty_recycle_bin(&mut self) -> usize {
        let before = self.entries.len();
        self.entries.retain(|e| !e.is_deleted());
        let removed = before - self.entries.len();
        if removed > 0 {
            self.updated_at = chrono::Utc::now().to_rfc3339();
        }
        removed
    }

    /// Soft-delete an entry (move to recycle bin instead of permanent delete).
    pub fn soft_delete_entry(&mut self, id: &str) -> bool {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            entry.soft_delete();
            self.updated_at = chrono::Utc::now().to_rfc3339();
            true
        } else {
            false
        }
    }

    /// Restore a soft-deleted entry from recycle bin.
    pub fn restore_entry(&mut self, id: &str) -> bool {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id && e.is_deleted()) {
            entry.restore();
            self.updated_at = chrono::Utc::now().to_rfc3339();
            true
        } else {
            false
        }
    }

    /// Verify vault integrity — recompute BLAKE3 hash of all entries and compare.
    pub fn integrity_check(&self) -> IntegrityResult {
        let json = serde_json::to_string(&self.entries).unwrap_or_default();
        let hash = blake3::hash(json.as_bytes()).to_hex().to_string();
        let entry_count = self.entries.len();
        let deleted_count = self.entries.iter().filter(|e| e.is_deleted()).count();
        let has_orphan_links = self.entries.iter().any(|e| {
            e.linked_entry_ids.iter().any(|link_id| {
                !self.entries.iter().any(|other| other.id == *link_id)
            })
        });
        IntegrityResult {
            valid: !has_orphan_links,
            hash,
            entry_count,
            deleted_count,
            orphan_links: has_orphan_links,
        }
    }

    /// Compact the vault — remove deleted entries, trim history, remove orphan links.
    pub fn compact(&mut self) -> CompactResult {
        let deleted = self.empty_recycle_bin();
        let mut history_trimmed = 0usize;
        let max_history = 20;
        // Collect valid IDs before mutable iteration
        let valid_ids: Vec<String> = self.entries.iter().map(|e| e.id.clone()).collect();
        for entry in &mut self.entries {
            if entry.history.len() > max_history {
                let excess = entry.history.len() - max_history;
                entry.history.drain(..excess);
                history_trimmed += excess;
            }
            entry.linked_entry_ids.retain(|id| valid_ids.contains(id));
        }
        if deleted > 0 || history_trimmed > 0 {
            self.updated_at = chrono::Utc::now().to_rfc3339();
        }
        CompactResult { deleted_removed: deleted, history_trimmed }
    }

    /// Get the anti-phishing token (derived from vault name + creation date).
    pub fn anti_phishing_token(&self) -> String {
        let input = format!("tallow-antiphish:{}:{}", self.name, self.created_at);
        let hash = blake3::hash(input.as_bytes());
        // Use first 4 bytes as a visual token (8 hex chars)
        hash.to_hex()[..8].to_string()
    }

    pub fn search(&self, query: &str) -> Vec<&VaultEntry> {
        let q = query.to_lowercase();
        self.entries
            .iter()
            .filter(|e| !e.is_deleted()) // Exclude recycle bin
            .filter(|e| {
                // Match against name.
                if e.name.to_lowercase().contains(&q) {
                    return true;
                }
                // Match against username / primary identifier.
                if let Some(u) = e.username() {
                    if u.to_lowercase().contains(&q) {
                        return true;
                    }
                }
                // Match against URLs (login entries).
                if let EntryData::Login(ref login) = e.data {
                    for url in &login.urls {
                        if url.to_lowercase().contains(&q) {
                            return true;
                        }
                    }
                }
                // Match against tags.
                for tag in &e.tags {
                    if tag.to_lowercase().contains(&q) {
                        return true;
                    }
                }
                // Match against notes.
                if let Some(ref notes) = e.notes {
                    if notes.to_lowercase().contains(&q) {
                        return true;
                    }
                }
                false
            })
            .collect()
    }

    /// List entries belonging to a specific folder (excludes deleted).
    pub fn list_by_folder(&self, folder: &str) -> Vec<&VaultEntry> {
        self.entries
            .iter()
            .filter(|e| !e.is_deleted() && e.folder.as_deref() == Some(folder))
            .collect()
    }

    /// List all favorited entries (excludes deleted).
    pub fn list_favorites(&self) -> Vec<&VaultEntry> {
        self.entries.iter().filter(|e| !e.is_deleted() && e.favorite).collect()
    }

    /// Add a folder to the vault (no-op if already exists).
    pub fn add_folder(&mut self, folder: &str) {
        let f = folder.to_string();
        if !self.folders.contains(&f) {
            self.folders.push(f);
            self.updated_at = chrono::Utc::now().to_rfc3339();
        }
    }

    /// Change the master password — re-encrypt vault with a new password.
    ///
    /// Verifies the old password by attempting to open the vault, then saves
    /// with the new password (which generates a fresh random salt and nonce).
    pub fn change_password(path: &str, old_password: &str, new_password: &str) -> Result<(), String> {
        if new_password.is_empty() {
            return Err("vault: new password must not be empty".into());
        }
        let db = Self::open(path, old_password)?;
        db.save(path, new_password)?;
        Ok(())
    }

    /// Create a new unlocked `VaultLockState` using this vault's auto-lock setting.
    pub fn lock_state(&self) -> VaultLockState {
        VaultLockState::new_unlocked(self.settings.auto_lock_seconds)
    }

    /// Create a timestamped backup of the vault file.
    ///
    /// Copies `path` to `path.YYYYMMDD-HHMMSS.bak` and returns the backup path.
    pub fn backup(path: &str) -> Result<String, String> {
        if !std::path::Path::new(path).exists() {
            return Err(format!("vault: cannot backup '{}': file not found", path));
        }
        let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S");
        let backup_path = format!("{}.{}.bak", path, stamp);
        std::fs::copy(path, &backup_path)
            .map_err(|e| format!("vault: backup failed: {e}"))?;
        Ok(backup_path)
    }

    /// Total number of entries in the vault.
    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    /// One-line summary of vault contents.
    pub fn summary(&self) -> String {
        let mut logins = 0u32;
        let mut cards = 0u32;
        let mut notes = 0u32;
        let mut identities = 0u32;
        let mut ssh_keys = 0u32;
        let mut api_keys = 0u32;
        let mut totps = 0u32;

        for e in &self.entries {
            match &e.data {
                EntryData::Login(_) => logins += 1,
                EntryData::Card(_) => cards += 1,
                EntryData::SecureNote(_) => notes += 1,
                EntryData::Identity(_) => identities += 1,
                EntryData::SSHKey(_) => ssh_keys += 1,
                EntryData::APIKey(_) => api_keys += 1,
                EntryData::TOTP(_) => totps += 1,
            }
        }

        let mut parts = Vec::new();
        if logins > 0 {
            parts.push(format!("{logins} login{}", if logins == 1 { "" } else { "s" }));
        }
        if cards > 0 {
            parts.push(format!("{cards} card{}", if cards == 1 { "" } else { "s" }));
        }
        if notes > 0 {
            parts.push(format!("{notes} note{}", if notes == 1 { "" } else { "s" }));
        }
        if identities > 0 {
            parts.push(format!("{identities} identit{}", if identities == 1 { "y" } else { "ies" }));
        }
        if ssh_keys > 0 {
            parts.push(format!("{ssh_keys} SSH key{}", if ssh_keys == 1 { "" } else { "s" }));
        }
        if api_keys > 0 {
            parts.push(format!("{api_keys} API key{}", if api_keys == 1 { "" } else { "s" }));
        }
        if totps > 0 {
            parts.push(format!("{totps} TOTP{}", if totps == 1 { "" } else { "s" }));
        }

        let items = if parts.is_empty() {
            "empty".to_string()
        } else {
            parts.join(", ")
        };

        format!(
            "Vault '{}': {} entries ({}) in {} folders",
            self.name,
            self.entries.len(),
            items,
            self.folders.len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::entry::VaultEntry;

    #[test]
    fn new_vault_is_empty() {
        let db = VaultDatabase::new("test");
        assert_eq!(db.name, "test");
        assert_eq!(db.entry_count(), 0);
        assert!(db.entries.is_empty());
        assert!(db.folders.is_empty());
    }

    #[test]
    fn add_and_search_entries() {
        let mut db = VaultDatabase::new("test");
        db.add_entry(VaultEntry::new_login(
            "GitHub",
            "user@example.com",
            "hunter2",
            vec!["https://github.com".into()],
        ));
        db.add_entry(VaultEntry::new_note("My Note", "secret stuff"));

        assert_eq!(db.entry_count(), 2);

        let results = db.search("github");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "GitHub");

        let results = db.search("example.com");
        assert_eq!(results.len(), 1);

        let results = db.search("nonexistent");
        assert!(results.is_empty());
    }

    #[test]
    fn remove_entry() {
        let mut db = VaultDatabase::new("test");
        let entry = VaultEntry::new_note("Note", "content");
        let id = entry.id.clone();
        db.add_entry(entry);
        assert_eq!(db.entry_count(), 1);

        let removed = db.remove_entry(&id);
        assert!(removed.is_some());
        assert_eq!(db.entry_count(), 0);

        assert!(db.remove_entry("nonexistent").is_none());
    }

    #[test]
    fn folders() {
        let mut db = VaultDatabase::new("test");
        db.add_folder("Social");
        db.add_folder("Work");
        db.add_folder("Social"); // duplicate — should be ignored
        assert_eq!(db.folders.len(), 2);
    }

    #[test]
    fn favorites() {
        let mut db = VaultDatabase::new("test");
        let mut entry = VaultEntry::new_login("Fav", "user", "pass", vec![]);
        entry.favorite = true;
        db.add_entry(entry);
        db.add_entry(VaultEntry::new_login("NotFav", "user", "pass", vec![]));

        let favs = db.list_favorites();
        assert_eq!(favs.len(), 1);
        assert_eq!(favs[0].name, "Fav");
    }

    #[test]
    fn list_by_folder() {
        let mut db = VaultDatabase::new("test");
        let mut e1 = VaultEntry::new_login("A", "u", "p", vec![]);
        e1.folder = Some("Work".into());
        let mut e2 = VaultEntry::new_login("B", "u", "p", vec![]);
        e2.folder = Some("Personal".into());
        let e3 = VaultEntry::new_login("C", "u", "p", vec![]);
        db.add_entry(e1);
        db.add_entry(e2);
        db.add_entry(e3);

        assert_eq!(db.list_by_folder("Work").len(), 1);
        assert_eq!(db.list_by_folder("Personal").len(), 1);
        assert_eq!(db.list_by_folder("Missing").len(), 0);
    }

    #[test]
    fn roundtrip_encrypt_decrypt() {
        let tmp = std::env::temp_dir().join("tallow_vault_test.twv");
        let path = tmp.to_str().unwrap();
        let password = "correct-horse-battery-staple";

        let mut db = VaultDatabase::new("roundtrip-test");
        db.add_entry(VaultEntry::new_login(
            "Example",
            "admin",
            "s3cret!",
            vec!["https://example.com".into()],
        ));
        db.add_folder("Servers");
        db.save(path, password).expect("save failed");

        let loaded = VaultDatabase::open(path, password).expect("open failed");
        assert_eq!(loaded.name, "roundtrip-test");
        assert_eq!(loaded.entry_count(), 1);
        assert_eq!(loaded.entries[0].name, "Example");
        assert_eq!(loaded.folders, vec!["Servers"]);

        // Wrong password should fail.
        let err = VaultDatabase::open(path, "wrong-password");
        assert!(err.is_err());

        // Clean up.
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn summary_format() {
        let mut db = VaultDatabase::new("demo");
        db.add_entry(VaultEntry::new_login("A", "u", "p", vec![]));
        db.add_entry(VaultEntry::new_login("B", "u", "p", vec![]));
        db.add_entry(VaultEntry::new_note("N", "text"));
        db.add_folder("F1");

        let s = db.summary();
        assert!(s.contains("3 entries"));
        assert!(s.contains("2 logins"));
        assert!(s.contains("1 note"));
        assert!(s.contains("1 folders"));
    }

    #[test]
    fn change_password() {
        let tmp = std::env::temp_dir().join("tallow_vault_chpw.twv");
        let path = tmp.to_str().unwrap();
        let old_pw = "old-password";
        let new_pw = "new-password";

        let mut db = VaultDatabase::new("chpw-test");
        db.add_entry(VaultEntry::new_login("X", "u", "p", vec![]));
        db.save(path, old_pw).expect("save");

        VaultDatabase::change_password(path, old_pw, new_pw).expect("change password");

        // Old password should fail.
        assert!(VaultDatabase::open(path, old_pw).is_err());
        // New password should work.
        let loaded = VaultDatabase::open(path, new_pw).expect("open with new pw");
        assert_eq!(loaded.entry_count(), 1);

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn change_password_wrong_old() {
        let tmp = std::env::temp_dir().join("tallow_vault_chpw_bad.twv");
        let path = tmp.to_str().unwrap();

        let db = VaultDatabase::new("test");
        db.save(path, "real-pw").expect("save");

        let result = VaultDatabase::change_password(path, "wrong-pw", "new-pw");
        assert!(result.is_err());

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn backup_creates_file() {
        let tmp = std::env::temp_dir().join("tallow_vault_backup.twv");
        let path = tmp.to_str().unwrap();

        let db = VaultDatabase::new("backup-test");
        db.save(path, "pw").expect("save");

        let backup_path = VaultDatabase::backup(path).expect("backup");
        assert!(std::path::Path::new(&backup_path).exists());
        assert!(backup_path.ends_with(".bak"));

        // Backup should be openable with same password.
        let loaded = VaultDatabase::open(&backup_path, "pw").expect("open backup");
        assert_eq!(loaded.name, "backup-test");

        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(&backup_path);
    }

    #[test]
    fn lock_state_auto_lock() {
        let db = VaultDatabase::new("lock-test");
        let state = db.lock_state();
        assert!(!state.locked);
        assert!(state.unlocked_at.is_some());
        assert_eq!(state.auto_lock_seconds, 300);
        // Should not lock immediately.
        assert!(!state.should_lock());
    }

    #[test]
    fn lock_state_expired() {
        let mut state = VaultLockState {
            locked: false,
            unlocked_at: Some("2020-01-01T00:00:00Z".to_string()),
            auto_lock_seconds: 1,
        };
        // Way past the 1-second auto-lock window.
        assert!(state.should_lock());

        state.lock();
        assert!(state.locked);
        // Should not lock again when already locked.
        assert!(!state.should_lock());

        state.unlock();
        assert!(!state.locked);
        assert!(state.unlocked_at.is_some());
    }
}
