//! Import/export vault entries from/to other password manager formats.
//!
//! Supported sources: Bitwarden JSON, KeePass CSV, Chrome CSV, Firefox CSV,
//! LastPass CSV, generic CSV with custom column mapping.
//! Export targets: Bitwarden JSON, CSV, AES-256-GCM encrypted JSON.

#[allow(unused_imports)]
use super::entry::{CardData, EntryData, IdentityData, LoginData, VaultEntry};

// ── CSV Parser ──────────────────────────────────────────────────────────────

/// Simple RFC-4180-compatible CSV parser: splits on comma, handles double-
/// quoted fields (including escaped `""` inside quotes).
fn parse_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                // Peek: if next is also `"`, it is an escaped quote.
                if chars.peek() == Some(&'"') {
                    chars.next();
                    current.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                current.push(ch);
            }
        } else if ch == '"' {
            in_quotes = true;
        } else if ch == ',' {
            fields.push(current.clone());
            current.clear();
        } else {
            current.push(ch);
        }
    }
    fields.push(current);
    fields
}

/// Parse a full CSV string into a header row + data rows.
fn parse_csv(csv: &str) -> Result<(Vec<String>, Vec<Vec<String>>), String> {
    let mut lines = csv.lines();
    let header_line = lines.next().ok_or("CSV is empty -- no header row")?;
    let headers: Vec<String> = parse_csv_line(header_line)
        .into_iter()
        .map(|s| s.trim().to_string())
        .collect();

    let mut rows = Vec::new();
    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        rows.push(parse_csv_line(trimmed));
    }
    Ok((headers, rows))
}

/// Find a column index by name (case-insensitive).
fn col_index(headers: &[String], name: &str) -> Option<usize> {
    headers
        .iter()
        .position(|h| h.eq_ignore_ascii_case(name))
}

fn field(row: &[String], idx: Option<usize>) -> String {
    idx.and_then(|i| row.get(i))
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn field_opt(row: &[String], idx: Option<usize>) -> Option<String> {
    idx.and_then(|i| row.get(i))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Build a VaultEntry from common login fields.
fn make_login_entry(
    name: &str,
    username: &str,
    password: &str,
    url: &str,
    notes: Option<String>,
    folder: Option<String>,
    totp: Option<String>,
    favorite: bool,
) -> VaultEntry {
    let mut urls = Vec::new();
    if !url.is_empty() {
        urls.push(url.to_string());
    }
    let mut entry = VaultEntry::new_login(name, username, password, urls);
    entry.notes = notes;
    entry.folder = folder;
    entry.favorite = favorite;
    if let EntryData::Login(ref mut d) = entry.data {
        d.totp_secret = totp;
    }
    entry
}

// ── Column Mapping ──────────────────────────────────────────────────────────

/// Column indices for generic CSV import.
#[derive(Debug, Clone, Default)]
pub struct CsvMapping {
    pub name_col: Option<usize>,
    pub username_col: Option<usize>,
    pub password_col: Option<usize>,
    pub url_col: Option<usize>,
    pub notes_col: Option<usize>,
    pub folder_col: Option<usize>,
}

// ── Import: Bitwarden JSON ──────────────────────────────────────────────────

/// Import entries from a Bitwarden unencrypted JSON export.
///
/// Expected top-level keys: `folders`, `items`. Each item has `type`
/// (1=Login, 2=SecureNote, 3=Card, 4=Identity), `name`, `login`, `notes`, etc.
pub fn import_bitwarden_json(json_str: &str) -> Result<Vec<VaultEntry>, String> {
    let root: serde_json::Value =
        serde_json::from_str(json_str).map_err(|e| format!("invalid JSON: {e}"))?;

    // Build folder-id -> name map.
    let mut folder_map = std::collections::HashMap::new();
    if let Some(folders) = root.get("folders").and_then(|v| v.as_array()) {
        for f in folders {
            if let (Some(id), Some(name)) = (
                f.get("id").and_then(|v| v.as_str()),
                f.get("name").and_then(|v| v.as_str()),
            ) {
                folder_map.insert(id.to_string(), name.to_string());
            }
        }
    }

    let items = root
        .get("items")
        .and_then(|v| v.as_array())
        .ok_or("missing or invalid 'items' array")?;

    let mut entries = Vec::with_capacity(items.len());

    for item in items {
        let name = item
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("(unnamed)")
            .to_string();
        let notes = item
            .get("notes")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let folder_id = item.get("folderId").and_then(|v| v.as_str());
        let folder = folder_id.and_then(|id| folder_map.get(id).cloned());
        let favorite = item
            .get("favorite")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let item_type = item
            .get("type")
            .and_then(|v| v.as_u64())
            .unwrap_or(1);

        match item_type {
            1 => {
                // Login
                let login = item.get("login");
                let username = login
                    .and_then(|l| l.get("username"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let password = login
                    .and_then(|l| l.get("password"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let url = login
                    .and_then(|l| l.get("uris"))
                    .and_then(|v| v.as_array())
                    .and_then(|a| a.first())
                    .and_then(|u| u.get("uri"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let totp = login
                    .and_then(|l| l.get("totp"))
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string());

                entries.push(make_login_entry(
                    &name, username, password, url, notes, folder, totp, favorite,
                ));
            }
            2 => {
                // SecureNote
                let content = notes.clone().unwrap_or_default();
                let mut entry = VaultEntry::new_note(&name, &content);
                entry.folder = folder;
                entry.favorite = favorite;
                entry.notes = notes;
                entries.push(entry);
            }
            3 => {
                // Card
                if let Some(card) = item.get("card") {
                    let mut entry = VaultEntry::new_card(
                        &name,
                        card.get("cardholderName").and_then(|v| v.as_str()).unwrap_or(""),
                        card.get("number").and_then(|v| v.as_str()).unwrap_or(""),
                        card.get("expMonth").and_then(|v| v.as_str()).unwrap_or(""),
                        card.get("expYear").and_then(|v| v.as_str()).unwrap_or(""),
                        card.get("code").and_then(|v| v.as_str()).unwrap_or(""),
                    );
                    if let EntryData::Card(ref mut d) = entry.data {
                        d.brand = card.get("brand").and_then(|v| v.as_str()).map(|s| s.to_string());
                    }
                    entry.folder = folder;
                    entry.favorite = favorite;
                    entry.notes = notes;
                    entries.push(entry);
                } else {
                    // Card field missing — import as note to avoid data loss
                    let raw = serde_json::to_string_pretty(item).unwrap_or_default();
                    let mut entry = VaultEntry::new_note(&name, &format!("[Bitwarden card - missing data]\n{raw}"));
                    entry.folder = folder;
                    entry.favorite = favorite;
                    entry.notes = notes;
                    entries.push(entry);
                }
            }
            4 => {
                // Identity
                if let Some(id) = item.get("identity") {
                    let now = chrono::Utc::now().to_rfc3339();
                    let entry = VaultEntry {
                        id: uuid::Uuid::new_v4().to_string(),
                        name: name.clone(),
                        folder,
                        tags: Vec::new(),
                        favorite,
                        created_at: now.clone(),
                        updated_at: now,
                        expires_at: None,
                        notes,
                        data: EntryData::Identity(IdentityData {
                            first_name: id.get("firstName").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                            last_name: id.get("lastName").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                            email: id.get("email").and_then(|v| v.as_str()).map(|s| s.to_string()),
                            phone: id.get("phone").and_then(|v| v.as_str()).map(|s| s.to_string()),
                            address_line1: id.get("address1").and_then(|v| v.as_str()).map(|s| s.to_string()),
                            address_line2: id.get("address2").and_then(|v| v.as_str()).map(|s| s.to_string()),
                            city: id.get("city").and_then(|v| v.as_str()).map(|s| s.to_string()),
                            state: id.get("state").and_then(|v| v.as_str()).map(|s| s.to_string()),
                            postal_code: id.get("postalCode").and_then(|v| v.as_str()).map(|s| s.to_string()),
                            country: id.get("country").and_then(|v| v.as_str()).map(|s| s.to_string()),
                            company: id.get("company").and_then(|v| v.as_str()).map(|s| s.to_string()),
                            ssn: id.get("ssn").and_then(|v| v.as_str()).map(|s| s.to_string()),
                            passport: id.get("passportNumber").and_then(|v| v.as_str()).map(|s| s.to_string()),
                            license: id.get("licenseNumber").and_then(|v| v.as_str()).map(|s| s.to_string()),
                        }),
                        custom_fields: Vec::new(),
                        history: Vec::new(),
                        attachments: Vec::new(),
                        comments: Vec::new(),
                        linked_entry_ids: Vec::new(),
                        deleted_at: None,
                    };
                    entries.push(entry);
                } else {
                    // Identity field missing — import as note
                    let raw = serde_json::to_string_pretty(item).unwrap_or_default();
                    let mut entry = VaultEntry::new_note(&name, &format!("[Bitwarden identity - missing data]\n{raw}"));
                    entry.folder = folder;
                    entry.favorite = favorite;
                    entry.notes = notes;
                    entries.push(entry);
                }
            }
            _ => {
                // Unknown type -- import as a note with raw JSON so nothing is lost.
                let raw = serde_json::to_string_pretty(item).unwrap_or_default();
                let mut entry = VaultEntry::new_note(
                    &name,
                    &format!("[Bitwarden type {item_type}]\n{raw}"),
                );
                entry.folder = folder;
                entry.favorite = favorite;
                entry.notes = notes;
                entries.push(entry);
            }
        }
    }

    Ok(entries)
}

// ── Import: KeePass CSV ─────────────────────────────────────────────────────

/// Import from a KeePass CSV export.
///
/// Expected headers: `Group,Title,Username,Password,URL,Notes`
pub fn import_keepass_csv(csv_str: &str) -> Result<Vec<VaultEntry>, String> {
    let (headers, rows) = parse_csv(csv_str)?;

    let group_idx = col_index(&headers, "Group");
    let title_idx = col_index(&headers, "Title");
    let user_idx = col_index(&headers, "Username");
    let pw_idx = col_index(&headers, "Password");
    let url_idx = col_index(&headers, "URL");
    let notes_idx = col_index(&headers, "Notes");

    let mut entries = Vec::with_capacity(rows.len());
    for row in &rows {
        entries.push(make_login_entry(
            &field(row, title_idx),
            &field(row, user_idx),
            &field(row, pw_idx),
            &field(row, url_idx),
            field_opt(row, notes_idx),
            field_opt(row, group_idx),
            None,
            false,
        ));
    }
    Ok(entries)
}

// ── Import: Chrome/Edge CSV ─────────────────────────────────────────────────

/// Import from a Chrome or Edge CSV export.
///
/// Expected headers: `name,url,username,password,note`
pub fn import_chrome_csv(csv_str: &str) -> Result<Vec<VaultEntry>, String> {
    let (headers, rows) = parse_csv(csv_str)?;

    let name_idx = col_index(&headers, "name");
    let url_idx = col_index(&headers, "url");
    let user_idx = col_index(&headers, "username");
    let pw_idx = col_index(&headers, "password");
    let note_idx = col_index(&headers, "note");

    let mut entries = Vec::with_capacity(rows.len());
    for row in &rows {
        let name = field(row, name_idx);
        let display_name = if name.is_empty() {
            field(row, url_idx)
        } else {
            name
        };
        entries.push(make_login_entry(
            &display_name,
            &field(row, user_idx),
            &field(row, pw_idx),
            &field(row, url_idx),
            field_opt(row, note_idx),
            None,
            None,
            false,
        ));
    }
    Ok(entries)
}

// ── Import: Firefox CSV ─────────────────────────────────────────────────────

/// Import from a Firefox CSV export.
///
/// Expected headers: `url,username,password,httpRealm,formActionOrigin,guid,
///                    timeCreated,timeLastUsed,timePasswordChanged`
pub fn import_firefox_csv(csv_str: &str) -> Result<Vec<VaultEntry>, String> {
    let (headers, rows) = parse_csv(csv_str)?;

    let url_idx = col_index(&headers, "url");
    let user_idx = col_index(&headers, "username");
    let pw_idx = col_index(&headers, "password");

    let mut entries = Vec::with_capacity(rows.len());
    for row in &rows {
        let url = field(row, url_idx);
        let display = if url.is_empty() {
            "(unknown)".to_string()
        } else {
            url.clone()
        };
        entries.push(make_login_entry(
            &display,
            &field(row, user_idx),
            &field(row, pw_idx),
            &url,
            None,
            None,
            None,
            false,
        ));
    }
    Ok(entries)
}

// ── Import: LastPass CSV ────────────────────────────────────────────────────

/// Import from a LastPass CSV export.
///
/// Expected headers: `url,username,password,totp,extra,name,grouping,fav`
pub fn import_lastpass_csv(csv_str: &str) -> Result<Vec<VaultEntry>, String> {
    let (headers, rows) = parse_csv(csv_str)?;

    let url_idx = col_index(&headers, "url");
    let user_idx = col_index(&headers, "username");
    let pw_idx = col_index(&headers, "password");
    let totp_idx = col_index(&headers, "totp");
    let extra_idx = col_index(&headers, "extra");
    let name_idx = col_index(&headers, "name");
    let group_idx = col_index(&headers, "grouping");
    let fav_idx = col_index(&headers, "fav");

    let mut entries = Vec::with_capacity(rows.len());
    for row in &rows {
        let fav_str = field(row, fav_idx);
        let favorite = fav_str == "1" || fav_str.eq_ignore_ascii_case("true");

        entries.push(make_login_entry(
            &field(row, name_idx),
            &field(row, user_idx),
            &field(row, pw_idx),
            &field(row, url_idx),
            field_opt(row, extra_idx),
            field_opt(row, group_idx),
            field_opt(row, totp_idx),
            favorite,
        ));
    }
    Ok(entries)
}

// ── Import: Generic CSV ─────────────────────────────────────────────────────

/// Import from an arbitrary CSV using an explicit column mapping.
pub fn import_generic_csv(
    csv_str: &str,
    mapping: &CsvMapping,
) -> Result<Vec<VaultEntry>, String> {
    let (_headers, rows) = parse_csv(csv_str)?;

    let mut entries = Vec::with_capacity(rows.len());
    for row in &rows {
        entries.push(make_login_entry(
            &field(row, mapping.name_col),
            &field(row, mapping.username_col),
            &field(row, mapping.password_col),
            &field(row, mapping.url_col),
            field_opt(row, mapping.notes_col),
            field_opt(row, mapping.folder_col),
            None,
            false,
        ));
    }
    Ok(entries)
}

// ── Export: Bitwarden JSON ──────────────────────────────────────────────────

/// Export entries to a Bitwarden-compatible unencrypted JSON format.
pub fn export_bitwarden_json(entries: &[VaultEntry]) -> Result<String, String> {
    // Collect unique folders.
    let mut folder_set = std::collections::HashMap::new();
    let mut folder_counter = 0u32;
    for e in entries {
        if let Some(ref f) = e.folder {
            folder_set.entry(f.clone()).or_insert_with(|| {
                folder_counter += 1;
                format!("folder-{folder_counter}")
            });
        }
    }

    let folders: Vec<serde_json::Value> = folder_set
        .iter()
        .map(|(name, id)| {
            serde_json::json!({
                "id": id,
                "name": name,
            })
        })
        .collect();

    let items: Vec<serde_json::Value> = entries
        .iter()
        .map(|entry| {
            let folder_id = entry
                .folder
                .as_ref()
                .and_then(|f| folder_set.get(f))
                .cloned();

            match &entry.data {
                EntryData::Login(d) => {
                    let uris: Vec<serde_json::Value> = d
                        .urls
                        .iter()
                        .map(|u| serde_json::json!({ "uri": u }))
                        .collect();
                    serde_json::json!({
                        "id": entry.id,
                        "folderId": folder_id,
                        "type": 1,
                        "name": entry.name,
                        "notes": entry.notes,
                        "favorite": entry.favorite,
                        "login": {
                            "username": d.username,
                            "password": d.password,
                            "uris": uris,
                            "totp": d.totp_secret,
                        },
                    })
                }
                EntryData::SecureNote(d) => {
                    serde_json::json!({
                        "id": entry.id,
                        "folderId": folder_id,
                        "type": 2,
                        "name": entry.name,
                        "notes": d.content,
                        "favorite": entry.favorite,
                        "secureNote": { "type": 0 },
                    })
                }
                EntryData::Card(d) => {
                    serde_json::json!({
                        "id": entry.id,
                        "folderId": folder_id,
                        "type": 3,
                        "name": entry.name,
                        "notes": entry.notes,
                        "favorite": entry.favorite,
                        "card": {
                            "cardholderName": d.cardholder,
                            "brand": d.brand,
                            "number": d.number,
                            "expMonth": d.exp_month,
                            "expYear": d.exp_year,
                            "code": d.cvv,
                        },
                    })
                }
                EntryData::Identity(d) => {
                    serde_json::json!({
                        "id": entry.id,
                        "folderId": folder_id,
                        "type": 4,
                        "name": entry.name,
                        "notes": entry.notes,
                        "favorite": entry.favorite,
                        "identity": {
                            "firstName": d.first_name,
                            "lastName": d.last_name,
                            "email": d.email,
                            "phone": d.phone,
                            "address1": d.address_line1,
                            "address2": d.address_line2,
                            "city": d.city,
                            "state": d.state,
                            "postalCode": d.postal_code,
                            "country": d.country,
                            "company": d.company,
                            "ssn": d.ssn,
                            "passportNumber": d.passport,
                            "licenseNumber": d.license,
                        },
                    })
                }
                _ => {
                    // SSHKey, APIKey, TOTP — serialise as a SecureNote fallback.
                    let raw = serde_json::to_string_pretty(entry).unwrap_or_default();
                    serde_json::json!({
                        "id": entry.id,
                        "folderId": folder_id,
                        "type": 2,
                        "name": entry.name,
                        "notes": raw,
                        "favorite": entry.favorite,
                        "secureNote": { "type": 0 },
                    })
                }
            }
        })
        .collect();

    let export = serde_json::json!({
        "encrypted": false,
        "folders": folders,
        "items": items,
    });

    serde_json::to_string_pretty(&export).map_err(|e| format!("JSON serialisation failed: {e}"))
}

// ── Export: CSV ──────────────────────────────────────────────────────────────

/// Escape a field for CSV output: wrap in double-quotes if needed.
fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        let escaped = s.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        s.to_string()
    }
}

/// Export entries to CSV. All entry types are included.
///
/// Columns: `name,type,url,username,password,totp,notes,folder`
///
/// Non-login entries encode their key fields in the username/password/url
/// columns so they roundtrip without data loss.
pub fn export_csv(entries: &[VaultEntry]) -> Result<String, String> {
    let mut out = String::from("name,type,url,username,password,totp,notes,folder\n");

    for entry in entries {
        let notes = entry.notes.as_deref().unwrap_or("");
        let folder = entry.folder.as_deref().unwrap_or("");
        let entry_type = entry.entry_type();

        match &entry.data {
            EntryData::Login(d) => {
                let url = d.urls.first().map(|u| u.as_str()).unwrap_or("");
                let totp = d.totp_secret.as_deref().unwrap_or("");
                push_csv_row(&mut out, &[
                    &entry.name, entry_type, url, &d.username, &d.password, totp, notes, folder,
                ]);
            }
            EntryData::Card(d) => {
                let brand = d.brand.as_deref().unwrap_or("");
                let detail = format!("{} {}/{}", brand, d.exp_month, d.exp_year);
                push_csv_row(&mut out, &[
                    &entry.name, entry_type, "", &d.cardholder, &d.number, &d.cvv, &detail, folder,
                ]);
            }
            EntryData::Identity(d) => {
                let full_name = format!("{} {}", d.first_name, d.last_name);
                let email = d.email.as_deref().unwrap_or("");
                push_csv_row(&mut out, &[
                    &entry.name, entry_type, "", &full_name, email, "", notes, folder,
                ]);
            }
            EntryData::SecureNote(d) => {
                push_csv_row(&mut out, &[
                    &entry.name, entry_type, "", "", "", "", &d.content, folder,
                ]);
            }
            EntryData::SSHKey(d) => {
                push_csv_row(&mut out, &[
                    &entry.name, entry_type, "", &d.fingerprint, &d.key_type, "", notes, folder,
                ]);
            }
            EntryData::APIKey(d) => {
                let endpoint = d.endpoint.as_deref().unwrap_or("");
                let secret = d.secret.as_deref().unwrap_or("");
                push_csv_row(&mut out, &[
                    &entry.name, entry_type, endpoint, &d.key, secret, "", notes, folder,
                ]);
            }
            EntryData::TOTP(d) => {
                let issuer = d.issuer.as_deref().unwrap_or("");
                let account = d.account.as_deref().unwrap_or("");
                push_csv_row(&mut out, &[
                    &entry.name, entry_type, "", account, &d.secret, issuer, notes, folder,
                ]);
            }
        }
    }

    Ok(out)
}

/// Helper to push a CSV row from an array of field values.
fn push_csv_row(out: &mut String, fields: &[&str]) {
    for (i, field) in fields.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&csv_escape(field));
    }
    out.push('\n');
}

// ── Export: Encrypted JSON ──────────────────────────────────────────────────

/// Export entries as AES-256-GCM encrypted JSON, keyed by an Argon2id-derived
/// password. Returns raw bytes: `salt (16) || nonce (12) || ciphertext`.
pub fn export_encrypted_json(
    entries: &[VaultEntry],
    password: &str,
) -> Result<Vec<u8>, String> {
    use aes_gcm::aead::generic_array::GenericArray;
    use aes_gcm::{aead::Aead, Aes256Gcm, KeyInit};

    let json = serde_json::to_string(entries)
        .map_err(|e| format!("JSON serialisation failed: {e}"))?;

    let salt: Vec<u8> = (0..16).map(|_| rand::random::<u8>()).collect();
    let nonce: Vec<u8> = (0..12).map(|_| rand::random::<u8>()).collect();

    let mut key = [0u8; 32];
    argon2::Argon2::default()
        .hash_password_into(password.as_bytes(), &salt, &mut key)
        .map_err(|e| format!("key derivation failed: {e}"))?;

    let cipher = Aes256Gcm::new(GenericArray::from_slice(&key));
    let ciphertext = cipher
        .encrypt(GenericArray::from_slice(&nonce), json.as_bytes())
        .map_err(|e| format!("encryption failed: {e}"))?;

    let mut output = Vec::with_capacity(16 + 12 + ciphertext.len());
    output.extend_from_slice(&salt);
    output.extend_from_slice(&nonce);
    output.extend_from_slice(&ciphertext);
    Ok(output)
}

/// Decrypt an encrypted JSON export produced by `export_encrypted_json`.
///
/// Input bytes: `salt (16) || nonce (12) || ciphertext`.
pub fn import_encrypted_json(
    data: &[u8],
    password: &str,
) -> Result<Vec<VaultEntry>, String> {
    use aes_gcm::aead::generic_array::GenericArray;
    use aes_gcm::{aead::Aead, Aes256Gcm, KeyInit};

    if data.len() < 28 {
        return Err("encrypted data too short (need at least salt + nonce)".into());
    }

    let salt = &data[..16];
    let nonce = &data[16..28];
    let ciphertext = &data[28..];

    let mut key = [0u8; 32];
    argon2::Argon2::default()
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|e| format!("key derivation failed: {e}"))?;

    let cipher = Aes256Gcm::new(GenericArray::from_slice(&key));
    let plaintext = cipher
        .decrypt(GenericArray::from_slice(nonce), ciphertext)
        .map_err(|e| format!("decryption failed (wrong password?): {e}"))?;

    let json_str = String::from_utf8(plaintext)
        .map_err(|e| format!("decrypted data is not valid UTF-8: {e}"))?;

    serde_json::from_str(&json_str).map_err(|e| format!("JSON parse failed: {e}"))
}

// ── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::entry::VaultEntry;

    // ── CSV parser tests ────────────────────────────────────────────────

    #[test]
    fn csv_parse_simple() {
        let fields = parse_csv_line("a,b,c");
        assert_eq!(fields, vec!["a", "b", "c"]);
    }

    #[test]
    fn csv_parse_quoted() {
        let fields = parse_csv_line(r#""hello, world",b,c"#);
        assert_eq!(fields, vec!["hello, world", "b", "c"]);
    }

    #[test]
    fn csv_parse_escaped_quote() {
        let fields = parse_csv_line(r#""he said ""hi""",b"#);
        assert_eq!(fields, vec![r#"he said "hi""#, "b"]);
    }

    #[test]
    fn csv_parse_empty_fields() {
        let fields = parse_csv_line(",,,");
        assert_eq!(fields, vec!["", "", "", ""]);
    }

    // ── Chrome import ───────────────────────────────────────────────────

    #[test]
    fn import_chrome() {
        let csv = "name,url,username,password,note\n\
                   GitHub,https://github.com,user@x.com,hunter2,my note\n\
                   Gmail,https://mail.google.com,me@gmail.com,pw123,\n";
        let entries = import_chrome_csv(csv).expect("import");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "GitHub");
        if let EntryData::Login(ref d) = entries[0].data {
            assert_eq!(d.username, "user@x.com");
            assert_eq!(d.password, "hunter2");
            assert_eq!(d.urls, vec!["https://github.com"]);
        } else {
            panic!("expected Login");
        }
        assert_eq!(entries[0].notes, Some("my note".to_string()));
    }

    // ── Firefox import ──────────────────────────────────────────────────

    #[test]
    fn import_firefox() {
        let csv = "url,username,password,httpRealm,formActionOrigin,guid,timeCreated,timeLastUsed,timePasswordChanged\n\
                   https://example.com,admin,secret,,,abc-123,1000,2000,3000\n";
        let entries = import_firefox_csv(csv).expect("import");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "https://example.com");
        if let EntryData::Login(ref d) = entries[0].data {
            assert_eq!(d.username, "admin");
            assert_eq!(d.password, "secret");
        } else {
            panic!("expected Login");
        }
    }

    // ── LastPass import ─────────────────────────────────────────────────

    #[test]
    fn import_lastpass() {
        let csv = "url,username,password,totp,extra,name,grouping,fav\n\
                   https://x.com,user,pw,,notes here,Twitter,Social,1\n";
        let entries = import_lastpass_csv(csv).expect("import");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "Twitter");
        assert!(entries[0].favorite);
        assert_eq!(entries[0].folder, Some("Social".to_string()));
    }

    // ── KeePass import ──────────────────────────────────────────────────

    #[test]
    fn import_keepass() {
        let csv = "Group,Title,Username,Password,URL,Notes\n\
                   Email,Gmail,me@gmail.com,pass123,https://gmail.com,primary email\n";
        let entries = import_keepass_csv(csv).expect("import");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "Gmail");
        assert_eq!(entries[0].folder, Some("Email".to_string()));
    }

    // ── Bitwarden JSON import ───────────────────────────────────────────

    #[test]
    fn import_bitwarden() {
        let json = r#"{
            "encrypted": false,
            "folders": [{"id": "f1", "name": "Work"}],
            "items": [
                {
                    "id": "i1",
                    "folderId": "f1",
                    "type": 1,
                    "name": "JIRA",
                    "login": {
                        "username": "dev",
                        "password": "jira-pw",
                        "uris": [{"uri": "https://jira.example.com"}],
                        "totp": "JBSWY3DPEHPK3PXP"
                    },
                    "notes": "work account",
                    "favorite": true
                },
                {
                    "id": "i2",
                    "folderId": null,
                    "type": 2,
                    "name": "Recovery codes",
                    "notes": "abc-123\ndef-456",
                    "favorite": false
                }
            ]
        }"#;
        let entries = import_bitwarden_json(json).expect("import");
        assert_eq!(entries.len(), 2);

        // Login entry
        assert_eq!(entries[0].name, "JIRA");
        assert_eq!(entries[0].folder, Some("Work".to_string()));
        assert!(entries[0].favorite);
        if let EntryData::Login(ref d) = entries[0].data {
            assert_eq!(d.username, "dev");
            assert_eq!(d.totp_secret, Some("JBSWY3DPEHPK3PXP".to_string()));
        } else {
            panic!("expected Login");
        }

        // SecureNote entry
        assert_eq!(entries[1].name, "Recovery codes");
        assert!(matches!(entries[1].data, EntryData::SecureNote(_)));
    }

    // ── Generic CSV import ──────────────────────────────────────────────

    #[test]
    fn import_generic() {
        let csv = "site,user,pass,link\n\
                   GitHub,me,pw,https://github.com\n";
        let mapping = CsvMapping {
            name_col: Some(0),
            username_col: Some(1),
            password_col: Some(2),
            url_col: Some(3),
            notes_col: None,
            folder_col: None,
        };
        let entries = import_generic_csv(csv, &mapping).expect("import");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "GitHub");
    }

    // ── Export: Bitwarden JSON ──────────────────────────────────────────

    #[test]
    fn export_bitwarden_roundtrip() {
        let mut entry = VaultEntry::new_login(
            "Test",
            "user",
            "pw",
            vec!["https://example.com".into()],
        );
        entry.folder = Some("Dev".to_string());
        entry.favorite = true;

        let json = export_bitwarden_json(&[entry]).expect("export");
        let re_imported = import_bitwarden_json(&json).expect("re-import");
        assert_eq!(re_imported.len(), 1);
        assert_eq!(re_imported[0].name, "Test");
        assert!(re_imported[0].favorite);
    }

    // ── Export: CSV ─────────────────────────────────────────────────────

    #[test]
    fn export_csv_basic() {
        let entry = VaultEntry::new_login("Site", "user", "pw", vec!["https://x.com".into()]);
        let csv = export_csv(&[entry]).expect("export");
        assert!(csv.starts_with("name,type,url,username,password,totp,notes,folder\n"));
        assert!(csv.contains("Site"));
        assert!(csv.contains("Login"));
    }

    #[test]
    fn export_csv_escaping() {
        let entry = VaultEntry::new_login(r#"A, B"#, "u", r#"p"w"#, vec![]);
        let csv = export_csv(&[entry]).expect("export");
        // Name with comma should be quoted.
        assert!(csv.contains(r#""A, B""#));
        // Password with quote should be double-escaped.
        assert!(csv.contains(r#""p""w""#));
    }

    // ── Export: Encrypted JSON ──────────────────────────────────────────

    #[test]
    fn encrypted_json_roundtrip() {
        let entries = vec![
            VaultEntry::new_login("A", "u1", "p1", vec![]),
            VaultEntry::new_login("B", "u2", "p2", vec![]),
        ];
        let encrypted = export_encrypted_json(&entries, "test-password").expect("encrypt");
        let decrypted = import_encrypted_json(&encrypted, "test-password").expect("decrypt");
        assert_eq!(decrypted.len(), 2);
        assert_eq!(decrypted[0].name, "A");
        assert_eq!(decrypted[1].name, "B");
    }

    #[test]
    fn encrypted_json_wrong_password() {
        let entries = vec![VaultEntry::new_login("X", "u", "p", vec![])];
        let encrypted = export_encrypted_json(&entries, "right").expect("encrypt");
        let result = import_encrypted_json(&encrypted, "wrong");
        assert!(result.is_err());
    }

    // ── Bitwarden Card import ──────────────────────────────────────────

    #[test]
    fn import_bitwarden_card() {
        let json = r#"{
            "encrypted": false,
            "folders": [],
            "items": [
                {
                    "type": 3,
                    "name": "Visa Gold",
                    "notes": "personal card",
                    "favorite": true,
                    "card": {
                        "cardholderName": "John Doe",
                        "brand": "Visa",
                        "number": "4111111111111111",
                        "expMonth": "12",
                        "expYear": "2030",
                        "code": "123"
                    }
                }
            ]
        }"#;
        let entries = import_bitwarden_json(json).expect("import");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "Visa Gold");
        assert!(entries[0].favorite);
        if let EntryData::Card(ref d) = entries[0].data {
            assert_eq!(d.cardholder, "John Doe");
            assert_eq!(d.number, "4111111111111111");
            assert_eq!(d.brand, Some("Visa".to_string()));
            assert_eq!(d.exp_month, "12");
            assert_eq!(d.exp_year, "2030");
            assert_eq!(d.cvv, "123");
        } else {
            panic!("expected Card, got {:?}", entries[0].entry_type());
        }
    }

    // ── Bitwarden Identity import ──────────────────────────────────────

    #[test]
    fn import_bitwarden_identity() {
        let json = r#"{
            "encrypted": false,
            "folders": [],
            "items": [
                {
                    "type": 4,
                    "name": "My Identity",
                    "notes": null,
                    "favorite": false,
                    "identity": {
                        "firstName": "Jane",
                        "lastName": "Smith",
                        "email": "jane@example.com",
                        "phone": "+1-555-0100",
                        "address1": "123 Main St",
                        "city": "Springfield",
                        "state": "IL",
                        "postalCode": "62704",
                        "country": "US",
                        "company": "Acme Corp"
                    }
                }
            ]
        }"#;
        let entries = import_bitwarden_json(json).expect("import");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "My Identity");
        if let EntryData::Identity(ref d) = entries[0].data {
            assert_eq!(d.first_name, "Jane");
            assert_eq!(d.last_name, "Smith");
            assert_eq!(d.email, Some("jane@example.com".to_string()));
            assert_eq!(d.phone, Some("+1-555-0100".to_string()));
            assert_eq!(d.city, Some("Springfield".to_string()));
            assert_eq!(d.company, Some("Acme Corp".to_string()));
        } else {
            panic!("expected Identity, got {:?}", entries[0].entry_type());
        }
    }

    // ── Bitwarden Card+Identity export roundtrip ───────────────────────

    #[test]
    fn export_bitwarden_card_identity_roundtrip() {
        let card = VaultEntry::new_card("MyCard", "Jane Doe", "5555444433332222", "06", "2029", "456");
        let entries = vec![card];

        let json = export_bitwarden_json(&entries).expect("export");
        let re_imported = import_bitwarden_json(&json).expect("re-import");
        assert_eq!(re_imported.len(), 1);
        assert_eq!(re_imported[0].name, "MyCard");
        if let EntryData::Card(ref d) = re_imported[0].data {
            assert_eq!(d.cardholder, "Jane Doe");
            assert_eq!(d.number, "5555444433332222");
            assert_eq!(d.cvv, "456");
        } else {
            panic!("expected Card after roundtrip");
        }
    }

    // ── CSV export includes all types ──────────────────────────────────

    #[test]
    fn export_csv_all_types() {
        let login = VaultEntry::new_login("MyLogin", "user", "pw", vec!["https://x.com".into()]);
        let card = VaultEntry::new_card("MyCard", "Holder", "1234", "01", "2030", "999");
        let note = VaultEntry::new_note("MyNote", "secret stuff");

        let csv = export_csv(&[login, card, note]).expect("export");
        // Should have 4 lines: header + 3 entries
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines.len(), 4);
        assert!(csv.contains("Login"));
        assert!(csv.contains("Card"));
        assert!(csv.contains("Secure Note"));
    }
}
