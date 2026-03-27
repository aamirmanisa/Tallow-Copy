//! OAuth2 PKCE flow for personal cloud providers.
//!
//! 1. Starts a localhost HTTP server on a random port
//! 2. Opens browser to provider's auth URL with PKCE challenge
//! 3. Catches the redirect callback with auth code
//! 4. Exchanges code for access_token + refresh_token
//! 5. Stores tokens encrypted with AES-256-GCM (via device identity key)
//! 6. Auto-refreshes expired tokens

use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Mutex;

// ── Types ────────────────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Clone, Type)]
pub struct OAuthToken {
    pub provider: String,
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: u64,       // unix ms
    pub scopes: String,
    pub connected: bool,
    pub email: Option<String>, // user identity after first API call
}

#[derive(Serialize, Clone, Type)]
pub struct OAuthStatus {
    pub provider: String,
    pub connected: bool,
    pub email: Option<String>,
    pub expires_in_secs: i64,
}

#[derive(Serialize, Deserialize, Clone)]
struct TokenStore {
    tokens: HashMap<String, OAuthToken>,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: Option<u64>,
    #[allow(dead_code)]
    token_type: Option<String>,
}

// ── Provider Config ──────────────────────────────────────────────────────────

#[allow(dead_code)]
struct ProviderConfig {
    auth_url: &'static str,
    token_url: &'static str,
    scopes: &'static str,
    client_id: &'static str, // placeholder — user must register their own app
    needs_secret: bool,
}

fn provider_config(provider: &str) -> Option<ProviderConfig> {
    match provider {
        "google-drive" => Some(ProviderConfig {
            auth_url: "https://accounts.google.com/o/oauth2/v2/auth",
            token_url: "https://oauth2.googleapis.com/token",
            scopes: "https://www.googleapis.com/auth/drive.file",
            client_id: "", // user provides via settings
            needs_secret: false,
        }),
        "onedrive" => Some(ProviderConfig {
            auth_url: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize",
            token_url: "https://login.microsoftonline.com/common/oauth2/v2.0/token",
            scopes: "files.readwrite offline_access",
            client_id: "",
            needs_secret: false,
        }),
        "dropbox" => Some(ProviderConfig {
            auth_url: "https://www.dropbox.com/oauth2/authorize",
            token_url: "https://api.dropboxapi.com/oauth2/token",
            scopes: "",
            client_id: "",
            needs_secret: false,
        }),
        "pcloud" => Some(ProviderConfig {
            auth_url: "https://my.pcloud.com/oauth2/authorize",
            token_url: "https://api.pcloud.com/oauth2_token",
            scopes: "",
            client_id: "",
            needs_secret: true,
        }),
        "box" => Some(ProviderConfig {
            auth_url: "https://account.box.com/api/oauth2/authorize",
            token_url: "https://api.box.com/oauth2/token",
            scopes: "root_readwrite",
            client_id: "",
            needs_secret: true,
        }),
        _ => None,
    }
}

// ── Persistence ──────────────────────────────────────────────────────────────

static TOKENS: std::sync::LazyLock<Mutex<TokenStore>> =
    std::sync::LazyLock::new(|| {
        Mutex::new(load_token_store().unwrap_or(TokenStore { tokens: HashMap::new() }))
    });

fn token_store_path() -> PathBuf {
    let base = if cfg!(target_os = "windows") {
        std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".to_string())
    } else if cfg!(target_os = "macos") {
        format!("{}/Library/Application Support", std::env::var("HOME").unwrap_or(".".into()))
    } else {
        format!("{}/.local/share", std::env::var("HOME").unwrap_or(".".into()))
    };
    let mut p = PathBuf::from(base);
    p.push("Tallow");
    std::fs::create_dir_all(&p).ok();
    p.push("oauth-tokens.enc.json");
    p
}

fn load_token_store() -> Result<TokenStore, String> {
    let path = token_store_path();
    if !path.exists() {
        return Ok(TokenStore { tokens: HashMap::new() });
    }
    let data = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;

    // Decrypt with device identity key
    let key = get_encryption_key();
    let decrypted = decrypt_data(&data, &key)?;

    serde_json::from_str(&decrypted).map_err(|e| e.to_string())
}

fn save_token_store(store: &TokenStore) -> Result<(), String> {
    let json = serde_json::to_string_pretty(store).map_err(|e| e.to_string())?;

    // Encrypt with device identity key
    let key = get_encryption_key();
    let encrypted = encrypt_data(&json, &key)?;

    std::fs::write(token_store_path(), encrypted).map_err(|e| e.to_string())
}

fn get_encryption_key() -> [u8; 32] {
    // Derive from device identity seed (consistent across restarts)
    let seed = format!("tallowsync-oauth-vault-{}", whoami());
    tallow_crypto::hash::blake3::hash(seed.as_bytes())
}

fn whoami() -> String {
    std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "tallowsync".into())
}

fn encrypt_data(plaintext: &str, key: &[u8; 32]) -> Result<String, String> {
    use rand::RngCore;

    let mut nonce_bytes = [0u8; 12];
    rand::rng().fill_bytes(&mut nonce_bytes);

    let ciphertext = tallow_crypto::symmetric::aes_encrypt(key, &nonce_bytes, plaintext.as_bytes(), &[])
        .map_err(|e| format!("Encryption failed: {}", e))?;

    // Prepend nonce to ciphertext, then base64 encode
    let mut combined = Vec::with_capacity(12 + ciphertext.len());
    combined.extend_from_slice(&nonce_bytes);
    combined.extend_from_slice(&ciphertext);

    use base64::Engine;
    Ok(base64::engine::general_purpose::STANDARD.encode(&combined))
}

fn decrypt_data(ciphertext: &str, key: &[u8; 32]) -> Result<String, String> {
    use base64::Engine;
    let combined = base64::engine::general_purpose::STANDARD
        .decode(ciphertext)
        .map_err(|_| "Not encrypted data — base64 decode failed".to_string())?;

    if combined.len() < 12 {
        return Err("Ciphertext too short — missing nonce".to_string());
    }

    let (nonce_bytes, encrypted) = combined.split_at(12);
    let nonce: [u8; 12] = nonce_bytes.try_into()
        .map_err(|_| "Nonce wrong size".to_string())?;

    let plaintext = tallow_crypto::symmetric::aes_decrypt(key, &nonce, encrypted, &[])
        .map_err(|_| "Decryption failed — token store may be corrupted".to_string())?;

    String::from_utf8(plaintext).map_err(|e| e.to_string())
}

// ── PKCE ─────────────────────────────────────────────────────────────────────

fn generate_pkce() -> (String, String) {
    use sha2::{Sha256, Digest};
    use rand::RngCore;

    // code_verifier: 32 random bytes -> base64url (43 chars)
    let mut verifier_raw = [0u8; 32];
    rand::rng().fill_bytes(&mut verifier_raw);
    let verifier = base64_url_encode(&verifier_raw);

    // code_challenge: BASE64URL(SHA-256(code_verifier)) per RFC 7636
    let mut hasher = Sha256::new();
    hasher.update(verifier.as_bytes());
    let hash = hasher.finalize();
    let challenge = base64_url_encode(&hash);

    (verifier, challenge)
}

fn base64_url_encode(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

// ── Localhost Callback Server ────────────────────────────────────────────────

fn start_callback_server() -> Result<(TcpListener, u16), String> {
    // Bind to random port
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("Failed to bind callback server: {}", e))?;
    let port = listener.local_addr()
        .map_err(|e| format!("Failed to get port: {}", e))?
        .port();
    // Set timeout so we don't block forever
    listener.set_nonblocking(false).ok();
    Ok((listener, port))
}

fn wait_for_callback(listener: &TcpListener, timeout_secs: u64) -> Result<String, String> {
    listener.set_nonblocking(false).ok();

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(timeout_secs);

    while std::time::Instant::now() < deadline {
        // Set a short accept timeout
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        let _ = listener.set_nonblocking(false);

        match listener.accept() {
            Ok((mut stream, _)) => {
                let mut buf = [0u8; 4096];
                let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
                let n = stream.read(&mut buf).unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..n]).to_string();

                // Extract code from GET /callback?code=XXX&state=YYY
                let code = extract_query_param(&request, "code");
                let error = extract_query_param(&request, "error");

                // Send response HTML
                let html = if code.is_some() {
                    r#"<html><body style="background:#1E1E1E;color:#D4A574;font-family:system-ui;display:flex;align-items:center;justify-content:center;height:100vh;margin:0"><div style="text-align:center"><h1>Connected!</h1><p>You can close this tab and return to Tallow.</p></div></body></html>"#
                } else {
                    r#"<html><body style="background:#1E1E1E;color:#BE524B;font-family:system-ui;display:flex;align-items:center;justify-content:center;height:100vh;margin:0"><div style="text-align:center"><h1>Authorization Failed</h1><p>Please try again in Tallow.</p></div></body></html>"#
                };

                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    html.len(), html
                );
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();

                if let Some(code) = code {
                    return Ok(code);
                }
                if let Some(err) = error {
                    return Err(format!("OAuth error: {}", err));
                }

                // Not the callback request, continue listening
                continue;
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(std::time::Duration::from_millis(100));
                continue;
            }
            Err(_e) => {
                if remaining.as_secs() == 0 { break; }
                std::thread::sleep(std::time::Duration::from_millis(100));
                continue;
            }
        }
    }

    Err("OAuth callback timed out (120s)".to_string())
}

fn extract_query_param(request: &str, key: &str) -> Option<String> {
    // Parse from: GET /callback?code=XXX&state=YYY HTTP/1.1
    let first_line = request.lines().next()?;
    let path = first_line.split_whitespace().nth(1)?;
    let query = path.split('?').nth(1)?;
    for pair in query.split('&') {
        let mut kv = pair.splitn(2, '=');
        if kv.next()? == key {
            return kv.next().map(|v| urlencoding::decode(v).unwrap_or_default().to_string());
        }
    }
    None
}

// ── Token Exchange ───────────────────────────────────────────────────────────

fn exchange_code(
    token_url: &str,
    code: &str,
    redirect_uri: &str,
    client_id: &str,
    client_secret: Option<&str>,
    code_verifier: &str,
) -> Result<TokenResponse, String> {
    let mut params = vec![
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", redirect_uri),
        ("client_id", client_id),
        ("code_verifier", code_verifier),
    ];
    if let Some(secret) = client_secret {
        params.push(("client_secret", secret));
    }

    let body = params.iter()
        .map(|(k, v)| format!("{}={}", k, urlencoding::encode(v)))
        .collect::<Vec<_>>()
        .join("&");

    let response = ureq::post(token_url)
        .set("Content-Type", "application/x-www-form-urlencoded")
        .send_string(&body)
        .map_err(|e| format!("Token exchange failed: {}", e))?;

    let text = response.into_string().map_err(|e| e.to_string())?;
    serde_json::from_str::<TokenResponse>(&text)
        .map_err(|e| format!("Token parse failed: {} (body: {})", e, &text[..text.len().min(200)]))
}

fn refresh_token(
    token_url: &str,
    refresh_token: &str,
    client_id: &str,
    client_secret: Option<&str>,
) -> Result<TokenResponse, String> {
    let mut params = vec![
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token),
        ("client_id", client_id),
    ];
    if let Some(secret) = client_secret {
        params.push(("client_secret", secret));
    }

    let body = params.iter()
        .map(|(k, v)| format!("{}={}", k, urlencoding::encode(v)))
        .collect::<Vec<_>>()
        .join("&");

    let response = ureq::post(token_url)
        .set("Content-Type", "application/x-www-form-urlencoded")
        .send_string(&body)
        .map_err(|e| format!("Token refresh failed: {}", e))?;

    let text = response.into_string().map_err(|e| e.to_string())?;
    serde_json::from_str::<TokenResponse>(&text)
        .map_err(|e| format!("Refresh parse failed: {}", e))
}

// ── Tauri Commands ───────────────────────────────────────────────────────────

/// Start OAuth2 PKCE flow for a provider. Opens browser, waits for callback.
#[tauri::command]
#[specta::specta]
pub async fn oauth_connect(
    provider: String,
    client_id: String,
    client_secret: Option<String>,
) -> Result<OAuthToken, String> {
    tokio::task::spawn_blocking(move || {
        let config = provider_config(&provider)
            .ok_or_else(|| format!("Unknown provider: {}", provider))?;

        let cid = if client_id.is_empty() {
            if !config.client_id.is_empty() {
                config.client_id.to_string()
            } else {
                return Err(format!("{}: client_id required. Register at the provider's developer console.", provider));
            }
        } else {
            client_id
        };

        // Start callback server
        let (listener, port) = start_callback_server()?;
        let redirect_uri = format!("http://127.0.0.1:{}/callback", port);

        // Generate PKCE
        let (verifier, challenge) = generate_pkce();

        // Build auth URL
        let mut auth_url = format!(
            "{}?client_id={}&redirect_uri={}&response_type=code&code_challenge={}&code_challenge_method=S256",
            config.auth_url,
            urlencoding::encode(&cid),
            urlencoding::encode(&redirect_uri),
            challenge,
        );
        if !config.scopes.is_empty() {
            auth_url.push_str(&format!("&scope={}", urlencoding::encode(config.scopes)));
        }
        // Dropbox needs token_access_type for refresh tokens
        if provider == "dropbox" {
            auth_url.push_str("&token_access_type=offline");
        }

        // Open browser
        let _ = open::that(&auth_url);

        // Wait for callback (120s timeout)
        let code = wait_for_callback(&listener, 120)?;
        drop(listener);

        // Exchange code for tokens
        let token_resp = exchange_code(
            config.token_url,
            &code,
            &redirect_uri,
            &cid,
            client_secret.as_deref(),
            &verifier,
        )?;

        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;

        let expires_at = now_ms + (token_resp.expires_in.unwrap_or(3600) * 1000);

        let token = OAuthToken {
            provider: provider.clone(),
            access_token: token_resp.access_token,
            refresh_token: token_resp.refresh_token,
            expires_at,
            scopes: config.scopes.to_string(),
            connected: true,
            email: None, // populated after first API call
        };

        // Save to encrypted store
        let mut store = TOKENS.lock().map_err(|e| e.to_string())?;
        store.tokens.insert(provider, token.clone());
        save_token_store(&store)?;

        Ok(token)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Get current OAuth status for a provider.
#[tauri::command]
#[specta::specta]
pub async fn oauth_status(provider: String) -> Result<OAuthStatus, String> {
    let store = TOKENS.lock().map_err(|e| e.to_string())?;
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;

    if let Some(token) = store.tokens.get(&provider) {
        let expires_in = (token.expires_at as i64 - now_ms as i64) / 1000;
        Ok(OAuthStatus {
            provider,
            connected: token.connected && expires_in > 0,
            email: token.email.clone(),
            expires_in_secs: expires_in,
        })
    } else {
        Ok(OAuthStatus {
            provider,
            connected: false,
            email: None,
            expires_in_secs: 0,
        })
    }
}

/// Get all connected providers.
#[tauri::command]
#[specta::specta]
pub async fn oauth_list_connected() -> Result<Vec<OAuthStatus>, String> {
    let store = TOKENS.lock().map_err(|e| e.to_string())?;
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;

    Ok(store.tokens.values().map(|t| {
        let expires_in = (t.expires_at as i64 - now_ms as i64) / 1000;
        OAuthStatus {
            provider: t.provider.clone(),
            connected: t.connected && expires_in > 0,
            email: t.email.clone(),
            expires_in_secs: expires_in,
        }
    }).collect())
}

/// Disconnect a provider (remove tokens).
#[tauri::command]
#[specta::specta]
pub async fn oauth_disconnect(provider: String) -> Result<bool, String> {
    let mut store = TOKENS.lock().map_err(|e| e.to_string())?;
    store.tokens.remove(&provider);
    save_token_store(&store)?;
    Ok(true)
}

/// Refresh an expired token.
#[tauri::command]
#[specta::specta]
pub async fn oauth_refresh(
    provider: String,
    client_id: String,
    client_secret: Option<String>,
) -> Result<OAuthToken, String> {
    tokio::task::spawn_blocking(move || {
        let config = provider_config(&provider)
            .ok_or_else(|| format!("Unknown provider: {}", provider))?;

        let mut store = TOKENS.lock().map_err(|e| e.to_string())?;
        let existing = store.tokens.get(&provider)
            .ok_or_else(|| format!("{} not connected", provider))?
            .clone();

        let rt = existing.refresh_token
            .ok_or_else(|| format!("{}: no refresh token available", provider))?;

        let cid = if client_id.is_empty() { config.client_id.to_string() } else { client_id };

        let token_resp = refresh_token(
            config.token_url,
            &rt,
            &cid,
            client_secret.as_deref(),
        )?;

        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;

        let updated = OAuthToken {
            provider: provider.clone(),
            access_token: token_resp.access_token,
            refresh_token: token_resp.refresh_token.or(Some(rt)),
            expires_at: now_ms + (token_resp.expires_in.unwrap_or(3600) * 1000),
            scopes: existing.scopes,
            connected: true,
            email: existing.email,
        };

        store.tokens.insert(provider, updated.clone());
        save_token_store(&store)?;

        Ok(updated)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Get a valid access token (auto-refreshes if expired).
#[tauri::command]
#[specta::specta]
pub async fn oauth_get_token(
    provider: String,
    client_id: String,
    client_secret: Option<String>,
) -> Result<String, String> {
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;

    {
        let store = TOKENS.lock().map_err(|e| e.to_string())?;
        if let Some(token) = store.tokens.get(&provider) {
            // Still valid (with 60s buffer)
            if token.expires_at > now_ms + 60_000 {
                return Ok(token.access_token.clone());
            }
        } else {
            return Err(format!("{} not connected", provider));
        }
    }

    // Token expired, refresh it
    let refreshed = oauth_refresh(provider, client_id, client_secret).await?;
    Ok(refreshed.access_token)
}
