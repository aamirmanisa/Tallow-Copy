//! Vault entry types — Login, Card, Identity, SecureNote, SSHKey, APIKey, TOTP.

use serde::{Deserialize, Serialize};

/// Unique entry identifier (UUIDv4 hex string).
pub type EntryId = String;

/// A single vault entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultEntry {
    pub id: EntryId,
    pub name: String,
    pub folder: Option<String>,
    pub tags: Vec<String>,
    pub favorite: bool,
    pub created_at: String,
    pub updated_at: String,
    pub expires_at: Option<String>,
    pub notes: Option<String>,
    pub data: EntryData,
    pub custom_fields: Vec<CustomField>,
    pub history: Vec<HistoryRecord>,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    #[serde(default)]
    pub comments: Vec<Comment>,
    #[serde(default)]
    pub linked_entry_ids: Vec<String>,
    #[serde(default)]
    pub deleted_at: Option<String>,
}

/// Comment on a vault entry (like Passbolt).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Comment {
    pub author: String,
    pub text: String,
    pub created_at: String,
}

/// Entry payload discriminated by type.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum EntryData {
    Login(LoginData),
    Card(CardData),
    Identity(IdentityData),
    SecureNote(SecureNoteData),
    SSHKey(SSHKeyData),
    APIKey(APIKeyData),
    TOTP(TOTPData),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginData {
    pub username: String,
    pub password: String,
    pub urls: Vec<String>,
    pub totp_secret: Option<String>,
    pub totp_digits: Option<u8>,
    pub totp_period: Option<u32>,
    pub totp_algorithm: Option<String>,
    pub passkey: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CardData {
    pub cardholder: String,
    pub number: String,
    pub brand: Option<String>,
    pub exp_month: String,
    pub exp_year: String,
    pub cvv: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdentityData {
    pub first_name: String,
    pub last_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub address_line1: Option<String>,
    pub address_line2: Option<String>,
    pub city: Option<String>,
    pub state: Option<String>,
    pub postal_code: Option<String>,
    pub country: Option<String>,
    pub company: Option<String>,
    pub ssn: Option<String>,
    pub passport: Option<String>,
    pub license: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecureNoteData {
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SSHKeyData {
    pub private_key: String,
    pub public_key: String,
    pub fingerprint: String,
    pub key_type: String,
    pub comment: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct APIKeyData {
    pub key: String,
    pub secret: Option<String>,
    pub endpoint: Option<String>,
    pub environment: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TOTPData {
    pub secret: String,
    pub issuer: Option<String>,
    pub account: Option<String>,
    pub digits: u8,
    pub period: u32,
    pub algorithm: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomField {
    pub name: String,
    pub value: String,
    pub hidden: bool,
    pub field_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryRecord {
    pub timestamp: String,
    pub field: String,
    pub old_value: String,
}

impl VaultEntry {
    pub fn new_login(name: &str, username: &str, password: &str, urls: Vec<String>) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.to_string(),
            folder: None,
            tags: Vec::new(),
            favorite: false,
            created_at: chrono::Utc::now().to_rfc3339(),
            updated_at: chrono::Utc::now().to_rfc3339(),
            expires_at: None,
            notes: None,
            data: EntryData::Login(LoginData {
                username: username.to_string(),
                password: password.to_string(),
                urls,
                totp_secret: None,
                totp_digits: None,
                totp_period: None,
                totp_algorithm: None,
                passkey: None,
            }),
            custom_fields: Vec::new(),
            history: Vec::new(),
            attachments: Vec::new(),
            comments: Vec::new(),
            linked_entry_ids: Vec::new(),
            deleted_at: None,
        }
    }

    pub fn new_card(name: &str, cardholder: &str, number: &str, exp_month: &str, exp_year: &str, cvv: &str) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.to_string(),
            folder: None,
            tags: Vec::new(),
            favorite: false,
            created_at: chrono::Utc::now().to_rfc3339(),
            updated_at: chrono::Utc::now().to_rfc3339(),
            expires_at: None,
            notes: None,
            data: EntryData::Card(CardData {
                cardholder: cardholder.to_string(),
                number: number.to_string(),
                brand: None,
                exp_month: exp_month.to_string(),
                exp_year: exp_year.to_string(),
                cvv: cvv.to_string(),
            }),
            custom_fields: Vec::new(),
            history: Vec::new(),
            attachments: Vec::new(),
            comments: Vec::new(),
            linked_entry_ids: Vec::new(),
            deleted_at: None,
        }
    }

    pub fn new_note(name: &str, content: &str) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.to_string(),
            folder: None,
            tags: Vec::new(),
            favorite: false,
            created_at: chrono::Utc::now().to_rfc3339(),
            updated_at: chrono::Utc::now().to_rfc3339(),
            expires_at: None,
            notes: None,
            data: EntryData::SecureNote(SecureNoteData { content: content.to_string() }),
            custom_fields: Vec::new(),
            history: Vec::new(),
            attachments: Vec::new(),
            comments: Vec::new(),
            linked_entry_ids: Vec::new(),
            deleted_at: None,
        }
    }

    pub fn new_ssh_key(name: &str, private_key: &str, public_key: &str, fingerprint: &str, key_type: &str) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.to_string(),
            folder: None,
            tags: Vec::new(),
            favorite: false,
            created_at: chrono::Utc::now().to_rfc3339(),
            updated_at: chrono::Utc::now().to_rfc3339(),
            expires_at: None,
            notes: None,
            data: EntryData::SSHKey(SSHKeyData {
                private_key: private_key.to_string(),
                public_key: public_key.to_string(),
                fingerprint: fingerprint.to_string(),
                key_type: key_type.to_string(),
                comment: None,
            }),
            custom_fields: Vec::new(),
            history: Vec::new(),
            attachments: Vec::new(),
            comments: Vec::new(),
            linked_entry_ids: Vec::new(),
            deleted_at: None,
        }
    }

    pub fn new_api_key(name: &str, key: &str, secret: Option<&str>, endpoint: Option<&str>) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.to_string(),
            folder: None,
            tags: Vec::new(),
            favorite: false,
            created_at: chrono::Utc::now().to_rfc3339(),
            updated_at: chrono::Utc::now().to_rfc3339(),
            expires_at: None,
            notes: None,
            data: EntryData::APIKey(APIKeyData {
                key: key.to_string(),
                secret: secret.map(|s| s.to_string()),
                endpoint: endpoint.map(|s| s.to_string()),
                environment: None,
            }),
            custom_fields: Vec::new(),
            history: Vec::new(),
            attachments: Vec::new(),
            comments: Vec::new(),
            linked_entry_ids: Vec::new(),
            deleted_at: None,
        }
    }

    pub fn new_totp(name: &str, secret: &str, issuer: Option<&str>, account: Option<&str>) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.to_string(),
            folder: None,
            tags: Vec::new(),
            favorite: false,
            created_at: chrono::Utc::now().to_rfc3339(),
            updated_at: chrono::Utc::now().to_rfc3339(),
            expires_at: None,
            notes: None,
            data: EntryData::TOTP(TOTPData {
                secret: secret.to_string(),
                issuer: issuer.map(|s| s.to_string()),
                account: account.map(|s| s.to_string()),
                digits: 6,
                period: 30,
                algorithm: "SHA1".to_string(),
            }),
            custom_fields: Vec::new(),
            history: Vec::new(),
            attachments: Vec::new(),
            comments: Vec::new(),
            linked_entry_ids: Vec::new(),
            deleted_at: None,
        }
    }

    /// Get the entry type as a string for display.
    pub fn entry_type(&self) -> &str {
        match &self.data {
            EntryData::Login(_) => "Login",
            EntryData::Card(_) => "Card",
            EntryData::Identity(_) => "Identity",
            EntryData::SecureNote(_) => "Secure Note",
            EntryData::SSHKey(_) => "SSH Key",
            EntryData::APIKey(_) => "API Key",
            EntryData::TOTP(_) => "TOTP",
        }
    }

    /// Get the username (for login entries) or primary identifier.
    pub fn username(&self) -> Option<&str> {
        match &self.data {
            EntryData::Login(d) => Some(&d.username),
            EntryData::Card(d) => Some(&d.cardholder),
            EntryData::Identity(d) => Some(&d.first_name),
            EntryData::APIKey(d) => Some(&d.key),
            EntryData::TOTP(d) => d.account.as_deref(),
            _ => None,
        }
    }

    /// Add a history record when a field changes.
    pub fn record_change(&mut self, field: &str, old_value: &str) {
        self.history.push(HistoryRecord {
            timestamp: chrono::Utc::now().to_rfc3339(),
            field: field.to_string(),
            old_value: old_value.to_string(),
        });
        self.updated_at = chrono::Utc::now().to_rfc3339();
    }

    /// Update password (with history tracking).
    pub fn update_password(&mut self, new_password: &str) {
        let old = match &self.data {
            EntryData::Login(d) => Some(d.password.clone()),
            _ => None,
        };
        if let Some(old_pw) = old {
            self.record_change("password", &old_pw);
            if let EntryData::Login(ref mut d) = self.data {
                d.password = new_password.to_string();
            }
        }
    }

    /// Update username (with history tracking).
    pub fn update_username(&mut self, new_username: &str) {
        let old = match &self.data {
            EntryData::Login(d) => Some(d.username.clone()),
            _ => None,
        };
        if let Some(old_user) = old {
            self.record_change("username", &old_user);
            if let EntryData::Login(ref mut d) = self.data {
                d.username = new_username.to_string();
            }
        }
    }

    /// Add a URL to login entry.
    pub fn add_url(&mut self, url: &str) {
        if let EntryData::Login(ref mut d) = self.data {
            let u = url.to_string();
            if !d.urls.contains(&u) {
                d.urls.push(u);
                self.updated_at = chrono::Utc::now().to_rfc3339();
            }
        }
    }

    /// Remove a URL from login entry.
    pub fn remove_url(&mut self, url: &str) {
        if let EntryData::Login(ref mut d) = self.data {
            if let Some(pos) = d.urls.iter().position(|u| u == url) {
                d.urls.remove(pos);
                self.updated_at = chrono::Utc::now().to_rfc3339();
            }
        }
    }

    /// Set TOTP secret on login entry.
    pub fn set_totp(&mut self, secret: &str, digits: u8, period: u32, algorithm: &str) {
        if let EntryData::Login(ref mut d) = self.data {
            d.totp_secret = Some(secret.to_string());
            d.totp_digits = Some(digits);
            d.totp_period = Some(period);
            d.totp_algorithm = Some(algorithm.to_string());
            self.updated_at = chrono::Utc::now().to_rfc3339();
        }
    }

    /// Add a custom field.
    /// field_type: "text", "hidden", "boolean", "linked"
    pub fn add_custom_field(&mut self, name: &str, value: &str, hidden: bool) {
        self.custom_fields.push(CustomField {
            name: name.to_string(),
            value: value.to_string(),
            hidden,
            field_type: if hidden { "hidden".to_string() } else { "text".to_string() },
        });
        self.updated_at = chrono::Utc::now().to_rfc3339();
    }

    /// Add a boolean custom field.
    pub fn add_boolean_field(&mut self, name: &str, value: bool) {
        self.custom_fields.push(CustomField {
            name: name.to_string(),
            value: value.to_string(),
            hidden: false,
            field_type: "boolean".to_string(),
        });
        self.updated_at = chrono::Utc::now().to_rfc3339();
    }

    /// Add a linked custom field (references another field in the entry).
    pub fn add_linked_field(&mut self, name: &str, linked_field: &str) {
        self.custom_fields.push(CustomField {
            name: name.to_string(),
            value: linked_field.to_string(),
            hidden: false,
            field_type: "linked".to_string(),
        });
        self.updated_at = chrono::Utc::now().to_rfc3339();
    }

    /// Toggle favorite.
    pub fn toggle_favorite(&mut self) {
        self.favorite = !self.favorite;
        self.updated_at = chrono::Utc::now().to_rfc3339();
    }

    /// Set folder.
    pub fn set_folder(&mut self, folder: &str) {
        self.folder = Some(folder.to_string());
        self.updated_at = chrono::Utc::now().to_rfc3339();
    }

    /// Add tag.
    pub fn add_tag(&mut self, tag: &str) {
        let t = tag.to_string();
        if !self.tags.contains(&t) {
            self.tags.push(t);
            self.updated_at = chrono::Utc::now().to_rfc3339();
        }
    }

    /// Remove tag.
    pub fn remove_tag(&mut self, tag: &str) {
        if let Some(pos) = self.tags.iter().position(|t| t == tag) {
            self.tags.remove(pos);
            self.updated_at = chrono::Utc::now().to_rfc3339();
        }
    }

    /// Set expiration.
    pub fn set_expiry(&mut self, expires_at: &str) {
        self.expires_at = Some(expires_at.to_string());
        self.updated_at = chrono::Utc::now().to_rfc3339();
    }

    /// Add an attachment.
    pub fn add_attachment(&mut self, attachment: Attachment) {
        self.attachments.push(attachment);
        self.updated_at = chrono::Utc::now().to_rfc3339();
    }

    /// Soft-delete entry (move to recycle bin).
    pub fn soft_delete(&mut self) {
        self.deleted_at = Some(chrono::Utc::now().to_rfc3339());
    }

    /// Restore soft-deleted entry.
    pub fn restore(&mut self) {
        self.deleted_at = None;
        self.updated_at = chrono::Utc::now().to_rfc3339();
    }

    /// Check if entry is in recycle bin.
    pub fn is_deleted(&self) -> bool {
        self.deleted_at.is_some()
    }

    /// Add a comment.
    pub fn add_comment(&mut self, author: &str, text: &str) {
        self.comments.push(Comment {
            author: author.to_string(),
            text: text.to_string(),
            created_at: chrono::Utc::now().to_rfc3339(),
        });
        self.updated_at = chrono::Utc::now().to_rfc3339();
    }

    /// Link to another entry (cross-reference).
    pub fn add_link(&mut self, entry_id: &str) {
        let id = entry_id.to_string();
        if !self.linked_entry_ids.contains(&id) {
            self.linked_entry_ids.push(id);
            self.updated_at = chrono::Utc::now().to_rfc3339();
        }
    }

    /// Remove a cross-reference link.
    pub fn remove_link(&mut self, entry_id: &str) {
        if let Some(pos) = self.linked_entry_ids.iter().position(|id| id == entry_id) {
            self.linked_entry_ids.remove(pos);
            self.updated_at = chrono::Utc::now().to_rfc3339();
        }
    }

    /// Remove an attachment by filename.
    pub fn remove_attachment(&mut self, filename: &str) -> Option<Attachment> {
        if let Some(pos) = self.attachments.iter().position(|a| a.filename == filename) {
            self.updated_at = chrono::Utc::now().to_rfc3339();
            Some(self.attachments.remove(pos))
        } else {
            None
        }
    }
}

/// Attachment stored in an entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attachment {
    pub filename: String,
    pub mime_type: String,
    pub size: usize,
    pub data_base64: String,
}

/// Sort entries by name (case-insensitive).
pub fn sort_by_name(entries: &mut [VaultEntry]) {
    entries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
}

/// Sort entries by updated_at date (newest first).
pub fn sort_by_date(entries: &mut [VaultEntry]) {
    entries.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
}

/// Sort entries by type name, then by name within each type.
pub fn sort_by_type(entries: &mut [VaultEntry]) {
    entries.sort_by(|a, b| {
        a.entry_type()
            .cmp(b.entry_type())
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
}

/// Filter entries by type string (e.g. "Login", "Card", "Identity").
pub fn filter_by_type<'a>(entries: &'a [VaultEntry], entry_type: &str) -> Vec<&'a VaultEntry> {
    entries
        .iter()
        .filter(|e| e.entry_type().eq_ignore_ascii_case(entry_type))
        .collect()
}

/// Filter entries by tag (case-insensitive).
pub fn filter_by_tag<'a>(entries: &'a [VaultEntry], tag: &str) -> Vec<&'a VaultEntry> {
    let tag_lower = tag.to_lowercase();
    entries
        .iter()
        .filter(|e| e.tags.iter().any(|t| t.to_lowercase() == tag_lower))
        .collect()
}

impl LoginData {
    /// Get the primary URL.
    pub fn primary_url(&self) -> Option<&str> {
        self.urls.first().map(|s| s.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_password_tracks_history() {
        let mut entry = VaultEntry::new_login("Test", "user", "old-pw", vec![]);
        entry.update_password("new-pw");
        if let EntryData::Login(ref d) = entry.data {
            assert_eq!(d.password, "new-pw");
        } else {
            panic!("expected Login");
        }
        assert_eq!(entry.history.len(), 1);
        assert_eq!(entry.history[0].field, "password");
        assert_eq!(entry.history[0].old_value, "old-pw");
    }

    #[test]
    fn update_username_tracks_history() {
        let mut entry = VaultEntry::new_login("Test", "old-user", "pw", vec![]);
        entry.update_username("new-user");
        if let EntryData::Login(ref d) = entry.data {
            assert_eq!(d.username, "new-user");
        } else {
            panic!("expected Login");
        }
        assert_eq!(entry.history.len(), 1);
        assert_eq!(entry.history[0].field, "username");
        assert_eq!(entry.history[0].old_value, "old-user");
    }

    #[test]
    fn add_and_remove_url() {
        let mut entry = VaultEntry::new_login("Test", "u", "p", vec!["https://a.com".into()]);
        entry.add_url("https://b.com");
        if let EntryData::Login(ref d) = entry.data {
            assert_eq!(d.urls.len(), 2);
        }
        // Duplicate add should be no-op
        entry.add_url("https://b.com");
        if let EntryData::Login(ref d) = entry.data {
            assert_eq!(d.urls.len(), 2);
        }
        entry.remove_url("https://a.com");
        if let EntryData::Login(ref d) = entry.data {
            assert_eq!(d.urls, vec!["https://b.com"]);
        }
    }

    #[test]
    fn set_totp() {
        let mut entry = VaultEntry::new_login("Test", "u", "p", vec![]);
        entry.set_totp("JBSWY3DPEHPK3PXP", 6, 30, "SHA1");
        if let EntryData::Login(ref d) = entry.data {
            assert_eq!(d.totp_secret, Some("JBSWY3DPEHPK3PXP".to_string()));
            assert_eq!(d.totp_digits, Some(6));
            assert_eq!(d.totp_period, Some(30));
            assert_eq!(d.totp_algorithm, Some("SHA1".to_string()));
        }
    }

    #[test]
    fn custom_fields() {
        let mut entry = VaultEntry::new_login("Test", "u", "p", vec![]);
        entry.add_custom_field("PIN", "1234", true);
        assert_eq!(entry.custom_fields.len(), 1);
        assert_eq!(entry.custom_fields[0].name, "PIN");
        assert_eq!(entry.custom_fields[0].value, "1234");
        assert!(entry.custom_fields[0].hidden);
        assert_eq!(entry.custom_fields[0].field_type, "hidden");
    }

    #[test]
    fn toggle_favorite() {
        let mut entry = VaultEntry::new_login("Test", "u", "p", vec![]);
        assert!(!entry.favorite);
        entry.toggle_favorite();
        assert!(entry.favorite);
        entry.toggle_favorite();
        assert!(!entry.favorite);
    }

    #[test]
    fn set_folder() {
        let mut entry = VaultEntry::new_login("Test", "u", "p", vec![]);
        assert!(entry.folder.is_none());
        entry.set_folder("Work");
        assert_eq!(entry.folder, Some("Work".to_string()));
    }

    #[test]
    fn tags() {
        let mut entry = VaultEntry::new_login("Test", "u", "p", vec![]);
        entry.add_tag("important");
        entry.add_tag("work");
        assert_eq!(entry.tags.len(), 2);
        // Duplicate should be no-op
        entry.add_tag("important");
        assert_eq!(entry.tags.len(), 2);
        entry.remove_tag("important");
        assert_eq!(entry.tags, vec!["work"]);
    }

    #[test]
    fn set_expiry() {
        let mut entry = VaultEntry::new_login("Test", "u", "p", vec![]);
        entry.set_expiry("2030-01-01T00:00:00Z");
        assert_eq!(entry.expires_at, Some("2030-01-01T00:00:00Z".to_string()));
    }

    #[test]
    fn attachments() {
        let mut entry = VaultEntry::new_login("Test", "u", "p", vec![]);
        assert!(entry.attachments.is_empty());
        let att = Attachment {
            filename: "doc.pdf".to_string(),
            mime_type: "application/pdf".to_string(),
            size: 1024,
            data_base64: "dGVzdA==".to_string(),
        };
        entry.add_attachment(att);
        assert_eq!(entry.attachments.len(), 1);
        assert_eq!(entry.attachments[0].filename, "doc.pdf");

        let removed = entry.remove_attachment("doc.pdf");
        assert!(removed.is_some());
        assert!(entry.attachments.is_empty());

        // Remove non-existent
        assert!(entry.remove_attachment("nope.txt").is_none());
    }

    #[test]
    fn sort_by_name_test() {
        let mut entries = vec![
            VaultEntry::new_login("Zebra", "u", "p", vec![]),
            VaultEntry::new_login("alpha", "u", "p", vec![]),
            VaultEntry::new_login("Beta", "u", "p", vec![]),
        ];
        sort_by_name(&mut entries);
        assert_eq!(entries[0].name, "alpha");
        assert_eq!(entries[1].name, "Beta");
        assert_eq!(entries[2].name, "Zebra");
    }

    #[test]
    fn sort_by_type_test() {
        let mut entries = vec![
            VaultEntry::new_note("Z-Note", "content"),
            VaultEntry::new_login("A-Login", "u", "p", vec![]),
            VaultEntry::new_card("B-Card", "holder", "1234", "01", "30", "999"),
        ];
        sort_by_type(&mut entries);
        assert_eq!(entries[0].entry_type(), "Card");
        assert_eq!(entries[1].entry_type(), "Login");
        assert_eq!(entries[2].entry_type(), "Secure Note");
    }

    #[test]
    fn filter_by_type_test() {
        let entries = vec![
            VaultEntry::new_login("A", "u", "p", vec![]),
            VaultEntry::new_note("B", "content"),
            VaultEntry::new_login("C", "u", "p", vec![]),
        ];
        let logins = filter_by_type(&entries, "Login");
        assert_eq!(logins.len(), 2);
        let notes = filter_by_type(&entries, "Secure Note");
        assert_eq!(notes.len(), 1);
    }

    #[test]
    fn filter_by_tag_test() {
        let mut e1 = VaultEntry::new_login("A", "u", "p", vec![]);
        e1.add_tag("work");
        let mut e2 = VaultEntry::new_login("B", "u", "p", vec![]);
        e2.add_tag("personal");
        let e3 = VaultEntry::new_login("C", "u", "p", vec![]);
        let entries = vec![e1, e2, e3];

        let work = filter_by_tag(&entries, "work");
        assert_eq!(work.len(), 1);
        assert_eq!(work[0].name, "A");

        let none = filter_by_tag(&entries, "missing");
        assert!(none.is_empty());
    }

    #[test]
    fn update_password_noop_on_non_login() {
        let mut entry = VaultEntry::new_note("Note", "content");
        entry.update_password("new-pw");
        // Should be a no-op; history empty
        assert!(entry.history.is_empty());
    }
}
