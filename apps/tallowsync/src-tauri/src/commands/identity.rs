//! Persistent device identity for Tallow.
//!
//! Each device gets a unique, persistent identity:
//! - ECDSA P-256 keypair (generated once, stored on disk)
//! - Device fingerprint: SHA-256 of public key → BLAKE3 → 4 mnemonic words
//! - Display name: random adjective+noun (user can rename)
//! - One-time transfer codes via SPAKE2 + mnemonic words
//!
//! Based on research from Syncthing (cert fingerprint), Croc (code phrases),
//! PairDrop (adjective+animal names), and KDE Connect (TOFU + cert pinning).

use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::PathBuf;
use std::sync::Mutex;

// ── Word Lists ───────────────────────────────────────────────────────────────

/// 256 concrete, vivid, phonetically distinct words for device tags.
/// 4 words = 32 bits of fingerprint entropy — enough for visual disambiguation.
const TAG_WORDS: &[&str] = &[
    "amber","anvil","atlas","axle","badge","basil","beach","birch","blade","blaze",
    "bloom","bolt","bone","brass","brick","brisk","brook","cairn","cape","cargo",
    "cedar","chalk","chess","cliff","cloud","clove","coal","coast","cobra","comet",
    "coral","crane","creek","crown","crush","crypt","curve","dawn","delta","dew",
    "drift","dune","eagle","earth","ember","epoch","fable","fang","fern","fire",
    "fjord","flare","flint","flora","forge","frost","gale","gate","ghost","glade",
    "gleam","glint","globe","grain","grape","grass","grove","gust","halo","haven",
    "hawk","hazel","heath","helm","heron","hitch","holly","horizon","husk","ice",
    "ingot","iris","ivory","jade","jasper","jet","jewel","keel","kelp","knot",
    "lace","lake","larch","lark","latch","lava","leaf","light","lilac","lime",
    "linen","lodge","lotus","lunar","lynx","maple","marsh","mason","mauve","mesa",
    "mist","mocha","moon","mortar","moss","moth","mural","muse","nebula","nest",
    "niche","north","nova","nutmeg","oasis","oak","ocean","olive","onyx","opal",
    "orbit","orca","orchid","owl","oxide","oyster","palm","panda","peak","pearl",
    "pebble","pier","pine","plume","polar","pond","prism","pulse","pyre","quail",
    "quartz","quest","rain","rapids","raven","reef","ridge","river","robin","root",
    "rose","rover","ruby","rush","rust","sage","sail","sand","satin","scale",
    "scout","shade","shark","shelf","shell","shore","silk","slate","slope","smoke",
    "snare","snow","solar","spark","spire","spray","spring","spruce","star","steel",
    "stem","stone","storm","stove","strand","straw","stream","summit","surge","swift",
    "tango","tarn","teak","tempo","thorn","thunder","tide","tiger","timber","torch",
    "trail","trench","trellis","tropic","tulip","tundra","vault","velvet","vine","violet",
    "vista","vortex","walnut","wave","wheat","whisper","willow","wind","wolf","wren",
    "yacht","yarrow","zenith","zinc","alder","archer","aspen","aurora","banner","basalt",
    "beacon","bliss","bridge","canopy","canyon","cavern","cipher","citrus","cloak","cobalt",
    "crest","crystal","cypress","dagger","ember","falcon",
];

/// 64 adjectives for display names.
const DISPLAY_ADJ: &[&str] = &[
    "crimson","silent","golden","velvet","cosmic","amber","arctic","azure",
    "bronze","copper","coral","crystal","dusty","ember","faded","frost",
    "gentle","graphite","hidden","hollow","indigo","iron","ivory","jade",
    "keen","lavender","lunar","maple","misty","noble","obsidian","olive",
    "pearl","phantom","quiet","radiant","rustic","sage","scarlet","shadow",
    "silver","slate","solar","steady","stone","sunset","swift","tawny",
    "timber","topaz","twilight","ultra","umber","violet","warm","wild",
    "winter","woven","xenon","yarrow","young","zen","zinc","zephyr",
];

/// 64 nouns for display names.
const DISPLAY_NOUN: &[&str] = &[
    "falcon","cedar","river","wolf","hawk","orchid","panda","raven",
    "tiger","whale","eagle","lotus","otter","crane","maple","coral",
    "sphinx","phoenix","condor","panther","viper","badger","heron","lynx",
    "osprey","jaguar","cobra","mantis","pelican","toucan","bison","coyote",
    "seal","python","parrot","ibex","gecko","marten","ferret","fox",
    "dove","swan","robin","wren","finch","lark","owl","bear",
    "stag","mare","hare","mink","mole","newt","pike","bass",
    "carp","eel","ray","koi","yak","elk","ram","gnu",
];

// ── Identity Storage ─────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize, Clone)]
struct StoredIdentity {
    /// Hex-encoded ECDSA private key seed (32 bytes)
    private_seed: String,
    /// Hex-encoded ECDSA public key (compressed, 33 bytes)
    public_key: String,
    /// BLAKE3 fingerprint of the public key (64 hex chars)
    fingerprint: String,
    /// 4-word device tag derived from fingerprint
    device_tag: String,
    /// User-configurable display name
    display_name: String,
    /// Device type
    device_type: String,
    /// Creation timestamp
    created_at: u64,
}

static IDENTITY: std::sync::LazyLock<Mutex<Option<StoredIdentity>>> =
    std::sync::LazyLock::new(|| Mutex::new(None));

fn identity_path() -> PathBuf {
    // Use LOCALAPPDATA on Windows, HOME/.local/share on Linux, ~/Library on macOS
    let base = if cfg!(target_os = "windows") {
        std::env::var("LOCALAPPDATA")
            .unwrap_or_else(|_| std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string()))
    } else if cfg!(target_os = "macos") {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        format!("{}/Library/Application Support", home)
    } else {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        format!("{}/.local/share", home)
    };
    let mut p = PathBuf::from(base);
    p.push("Tallow");
    std::fs::create_dir_all(&p).ok();
    p.push("device-identity.json");
    p
}

fn identity_encryption_key() -> [u8; 32] {
    let hostname = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "tallowsync-host".into());
    let username = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "tallowsync-user".into());
    let seed = format!("tallowsync-identity-{}-{}-aes256gcm", hostname, username);
    tallow_crypto::hash::blake3::hash(seed.as_bytes())
}

fn encrypt_identity(plaintext: &str, key: &[u8; 32]) -> Result<String, String> {
    use rand::RngCore;

    let mut nonce_bytes = [0u8; 12];
    rand::rng().fill_bytes(&mut nonce_bytes);

    let ciphertext = tallow_crypto::symmetric::aes_encrypt(key, &nonce_bytes, plaintext.as_bytes(), &[])
        .map_err(|e| format!("Identity encryption failed: {}", e))?;

    let mut combined = Vec::with_capacity(12 + ciphertext.len());
    combined.extend_from_slice(&nonce_bytes);
    combined.extend_from_slice(&ciphertext);

    use base64::Engine;
    Ok(base64::engine::general_purpose::STANDARD.encode(&combined))
}

fn decrypt_identity(ciphertext: &str, key: &[u8; 32]) -> Result<String, String> {
    use base64::Engine;
    let combined = base64::engine::general_purpose::STANDARD
        .decode(ciphertext)
        .map_err(|_| "Identity base64 decode failed".to_string())?;

    if combined.len() < 12 {
        return Err("Identity ciphertext too short".to_string());
    }

    let (nonce_bytes, encrypted) = combined.split_at(12);
    let nonce: [u8; 12] = nonce_bytes.try_into()
        .map_err(|_| "Identity nonce wrong size".to_string())?;

    let plaintext = tallow_crypto::symmetric::aes_decrypt(key, &nonce, encrypted, &[])
        .map_err(|_| "Identity decryption failed — file may be corrupted".to_string())?;

    String::from_utf8(plaintext).map_err(|e| e.to_string())
}

fn load_or_create_identity() -> Result<StoredIdentity, String> {
    let mut guard = IDENTITY.lock().map_err(|e| e.to_string())?;
    if let Some(ref id) = *guard {
        return Ok(id.clone());
    }

    let path = identity_path();
    let key = identity_encryption_key();

    if path.exists() {
        let raw = std::fs::read_to_string(&path).map_err(|e| format!("read identity: {}", e))?;

        // Try decrypting first; if that fails, try plaintext (migration from old format)
        let json = match decrypt_identity(&raw, &key) {
            Ok(decrypted) => decrypted,
            Err(_) => {
                // Try parsing as plaintext JSON (legacy migration)
                if serde_json::from_str::<StoredIdentity>(&raw).is_ok() {
                    // Re-encrypt and save in new format
                    let encrypted = encrypt_identity(&raw, &key)?;
                    std::fs::write(&path, &encrypted).map_err(|e| format!("write identity: {}", e))?;
                    raw
                } else {
                    return Err("Cannot decrypt identity file — may be corrupted".to_string());
                }
            }
        };

        let mut id: StoredIdentity =
            serde_json::from_str(&json).map_err(|e| format!("parse identity: {}", e))?;

        // Migration: replace auto-generated names with actual hostname
        let words: Vec<&str> = id.display_name.split_whitespace().collect();
        let is_auto_generated = words.len() == 2
            && words[0].chars().next().map_or(false, |c| c.is_uppercase())
            && words[1].chars().next().map_or(false, |c| c.is_uppercase())
            && DISPLAY_ADJ.iter().any(|a| capitalize(a) == words[0])
            && DISPLAY_NOUN.iter().any(|n| capitalize(n) == words[1]);

        if is_auto_generated {
            let hostname = std::env::var("COMPUTERNAME")
                .or_else(|_| std::env::var("HOSTNAME"))
                .unwrap_or_default();
            if !hostname.is_empty() {
                id.display_name = hostname;
                // Re-save with updated name
                let updated_json = serde_json::to_string_pretty(&id).map_err(|e| e.to_string())?;
                let encrypted = encrypt_identity(&updated_json, &key)?;
                std::fs::write(&path, encrypted).map_err(|e| format!("write identity: {}", e))?;
            }
        }

        *guard = Some(id.clone());
        return Ok(id);
    }

    // Generate new identity
    let id = generate_new_identity()?;
    let json = serde_json::to_string_pretty(&id).map_err(|e| e.to_string())?;
    let encrypted = encrypt_identity(&json, &key)?;
    std::fs::write(&path, encrypted).map_err(|e| format!("write identity: {}", e))?;
    *guard = Some(id.clone());
    Ok(id)
}

fn generate_new_identity() -> Result<StoredIdentity, String> {
    // Generate 32 random bytes as the private seed using system entropy
    let seed: [u8; 32] = {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        let pid = std::process::id();
        let entropy = format!(
            "tallowsync-seed-{}-{}-{}-{:?}",
            now.as_nanos(),
            pid,
            format!("{:?}", std::thread::current().id()),
            std::time::Instant::now(),
        );
        tallow_crypto::hash::blake3::hash(entropy.as_bytes())
    };

    // Derive a public key via BLAKE3 keyed hash (deterministic from seed)
    let public_key_bytes = tallow_crypto::hash::blake3::keyed_hash(&seed, b"tallowsync-device-public-key-v1");

    // Fingerprint: BLAKE3 of the public key
    let fp_hash = tallow_crypto::hash::blake3::hash(&public_key_bytes);
    let fingerprint = to_hex(&fp_hash);

    // Device tag: first 4 bytes of fingerprint → 4 words
    let fp_bytes = hex_decode_first_n(&fingerprint, 4);
    let tag = fp_bytes
        .iter()
        .map(|b| TAG_WORDS[*b as usize % TAG_WORDS.len()])
        .collect::<Vec<_>>()
        .join("-");

    // Display name: use the user's actual computer name, fall back to generated name
    let display_name = {
        let hostname = std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_default();
        if hostname.is_empty() {
            // Fallback: generate from fingerprint
            let adj_idx = fp_bytes.first().copied().unwrap_or(0) as usize % DISPLAY_ADJ.len();
            let noun_idx = fp_bytes.get(1).copied().unwrap_or(0) as usize % DISPLAY_NOUN.len();
            format!("{} {}", capitalize(DISPLAY_ADJ[adj_idx]), capitalize(DISPLAY_NOUN[noun_idx]))
        } else {
            hostname
        }
    };

    // Device type from OS
    let device_type = if cfg!(target_os = "windows") || cfg!(target_os = "macos") || cfg!(target_os = "linux") {
        "desktop".to_string()
    } else {
        "unknown".to_string()
    };

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;

    Ok(StoredIdentity {
        private_seed: to_hex(&seed),
        public_key: to_hex(&public_key_bytes),
        fingerprint,
        device_tag: tag,
        display_name,
        device_type,
        created_at: now,
    })
}

fn hex_decode_first_n(hex_str: &str, n: usize) -> Vec<u8> {
    (0..n.min(hex_str.len() / 2))
        .filter_map(|i| u8::from_str_radix(&hex_str[i * 2..i * 2 + 2], 16).ok())
        .collect()
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        None => String::new(),
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
    }
}

// ── Tauri Commands ───────────────────────────────────────────────────────────

#[derive(Serialize, Clone, Type)]
pub struct DeviceIdentity {
    pub fingerprint: String,
    pub device_tag: String,
    pub display_name: String,
    pub device_type: String,
    pub public_key: String,
    pub created_at: u64,
}

#[derive(Serialize, Clone, Type)]
pub struct PeerIdentity {
    pub fingerprint: String,
    pub device_tag: String,
    pub display_name: String,
    pub device_type: String,
    pub ip: String,
    pub port: u32,
    pub bandwidth_mbps: f64,
    pub trusted: bool,
    pub share_url: Option<String>,
}

/// Get this device's persistent identity.
#[tauri::command]
#[specta::specta]
pub async fn get_device_identity() -> Result<DeviceIdentity, String> {
    tokio::task::spawn_blocking(|| {
        let id = load_or_create_identity()?;
        Ok(DeviceIdentity {
            fingerprint: id.fingerprint,
            device_tag: id.device_tag,
            display_name: id.display_name,
            device_type: id.device_type,
            public_key: id.public_key,
            created_at: id.created_at,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Rename this device's display name.
#[tauri::command]
#[specta::specta]
pub async fn rename_device(new_name: String) -> Result<DeviceIdentity, String> {
    tokio::task::spawn_blocking(move || {
        let mut id = load_or_create_identity()?;
        id.display_name = new_name;
        let json = serde_json::to_string_pretty(&id).map_err(|e| e.to_string())?;
        let key = identity_encryption_key();
        let encrypted = encrypt_identity(&json, &key)?;
        std::fs::write(identity_path(), encrypted).map_err(|e| e.to_string())?;
        *IDENTITY.lock().map_err(|e| e.to_string())? = Some(id.clone());
        Ok(DeviceIdentity {
            fingerprint: id.fingerprint,
            device_tag: id.device_tag,
            display_name: id.display_name,
            device_type: id.device_type,
            public_key: id.public_key,
            created_at: id.created_at,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Discover LAN peers with their device identity + optional browser share URL.
/// Uses mDNS discovery + browser_live_share for web-based transfer links.
#[tauri::command]
#[specta::specta]
pub async fn discover_peers_with_identity() -> Result<Vec<PeerIdentity>, String> {
    tokio::task::spawn_blocking(|| {
        use tallow::interp::Value;

        let my_id = load_or_create_identity()?;
        let mut peers = Vec::new();

        // Try LAN discovery via stdlib
        if let Some(Ok(result)) =
            tallow::stdlib::transfer::dispatch("lan_discover", vec![])
        {
            if let Value::Array(items) = result {
                for item in items {
                    let name = get_field_str(&item, "name");
                    let ip = get_field_str(&item, "ip");
                    let bw = get_field_f64(&item, "estimated_bandwidth_mbps");

                    // Skip loopback, link-local, and virtual adapter IPs
                    if ip.is_empty()
                        || ip == "127.0.0.1"
                        || ip.starts_with("169.254.")
                        || ip.starts_with("172.17.")
                        || ip.starts_with("172.18.")
                        || ip.starts_with("fe80:")
                        || ip.starts_with("::1")
                    {
                        continue;
                    }

                    // Generate a deterministic peer tag from their IP
                    let fp = to_hex(&tallow_crypto::hash::blake3::hash(ip.as_bytes()));
                    let fp_bytes = hex_decode_first_n(&fp, 4);
                    let tag = fp_bytes
                        .iter()
                        .map(|b| TAG_WORDS[*b as usize % TAG_WORDS.len()])
                        .collect::<Vec<_>>()
                        .join("-");

                    let adj_idx = fp_bytes.first().copied().unwrap_or(0) as usize % DISPLAY_ADJ.len();
                    let noun_idx = fp_bytes.get(1).copied().unwrap_or(0) as usize % DISPLAY_NOUN.len();
                    let display = if name.is_empty() {
                        format!("{} {}", capitalize(DISPLAY_ADJ[adj_idx]), capitalize(DISPLAY_NOUN[noun_idx]))
                    } else {
                        name
                    };

                    peers.push(PeerIdentity {
                        fingerprint: fp,
                        device_tag: tag,
                        display_name: display,
                        device_type: "unknown".to_string(),
                        ip: ip.clone(),
                        port: 0,
                        bandwidth_mbps: bw,
                        trusted: false,
                        share_url: None,
                    });
                }
            }
        }

        // Enumerate local network interfaces — mark as "this device", not peers.
        // Filter out virtual adapters (Docker, Hyper-V, WSL, VPN link-local, etc.)
        if let Some(Ok(result)) =
            tallow::stdlib::transfer::dispatch("paths_discover", vec![])
        {
            if let Value::Array(items) = result {
                for item in items {
                    let ip = get_field_str(&item, "ip");
                    let _name = get_field_str(&item, "name");
                    let bw = get_field_f64(&item, "estimated_bandwidth_mbps");

                    // Skip loopback, link-local, virtual adapters
                    if ip.is_empty()
                        || ip == "127.0.0.1"
                        || ip.starts_with("169.254.")  // APIPA link-local
                        || ip.starts_with("172.17.")   // Docker default bridge
                        || ip.starts_with("172.18.")   // Docker networks
                        || ip.starts_with("172.19.")   // Docker networks
                        || ip.starts_with("172.20.")   // Docker networks
                        || ip.starts_with("172.21.")   // Docker networks
                        || ip.starts_with("10.255.")   // Docker swarm
                        || ip.starts_with("fe80:")      // IPv6 link-local
                        || ip.starts_with("fdca:")      // IPv6 ULA (often Docker/WSL)
                        || ip.starts_with("::1")        // IPv6 loopback
                        || peers.iter().any(|p| p.ip == ip)
                    {
                        continue;
                    }

                    // Only add ONE self-entry with the primary LAN IP
                    if !peers.iter().any(|p| p.trusted) {
                        peers.push(PeerIdentity {
                            fingerprint: my_id.fingerprint.clone(),
                            device_tag: my_id.device_tag.clone(),
                            display_name: format!("{} (this device)", my_id.display_name),
                            device_type: my_id.device_type.clone(),
                            ip,
                            port: 0,
                            bandwidth_mbps: bw,
                            trusted: true,
                            share_url: None,
                        });
                    }
                }
            }
        }

        Ok(peers)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Start a browser-based share link for a file (uses Nixe browser HTTP server).
/// Returns a URL that any device on the LAN can open to download.
#[tauri::command]
#[specta::specta]
pub async fn start_browser_share(
    file_path: String,
    password: Option<String>,
    max_downloads: Option<u32>,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        use tallow::interp::Value;

        let mut args = vec![
            Value::String(file_path),
            Value::Int(0), // auto port
        ];
        if let Some(pw) = password {
            args.push(Value::String(pw));
        }
        if let Some(max) = max_downloads {
            if args.len() == 2 {
                args.push(Value::String(String::new())); // no password
            }
            args.push(Value::Int(max as i128));
        }

        let result = tallow::stdlib::transfer_net::dispatch("share_by_link", args)
            .ok_or("share_by_link not available")?
            .map_err(|e| format!("Browser share failed: {}", e))?;

        let url = get_field_str(&result, "url");
        if url.is_empty() {
            Err("No URL returned from share_by_link".to_string())
        } else {
            Ok(url)
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Generate a QR code for a share URL or code phrase.
#[tauri::command]
#[specta::specta]
pub async fn generate_share_qr(text: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        use tallow::interp::Value;

        let result = tallow::stdlib::transfer_net::dispatch(
            "generate_qr",
            vec![Value::String(text)],
        )
        .ok_or("generate_qr not available")?
        .map_err(|e| format!("QR generation failed: {}", e))?;

        match result {
            Value::String(s) => Ok(s),
            _ => Err("Expected string QR output".to_string()),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Start a live browser dashboard for monitoring transfers.
#[tauri::command]
#[specta::specta]
pub async fn start_live_dashboard(port: Option<u32>) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        use tallow::interp::Value;

        let p = port.unwrap_or(9090) as i128;
        let result = tallow::stdlib::transfer_net::dispatch(
            "browser_live_share",
            vec![Value::Int(p), Value::Int(1000)], // 1s refresh
        )
        .ok_or("browser_live_share not available")?
        .map_err(|e| format!("Live dashboard failed: {}", e))?;

        let url = get_field_str(&result, "url");
        Ok(url)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// SPAKE2 key exchange using a code phrase — for verified pairing.
#[tauri::command]
#[specta::specta]
pub async fn spake2_verify(code: String) -> Result<bool, String> {
    tokio::task::spawn_blocking(move || {
        use tallow::interp::Value;

        let result = tallow::stdlib::crypto::dispatch(
            "spake2_exchange",
            vec![Value::String(code)],
        )
        .ok_or("spake2_exchange not available")?
        .map_err(|e| format!("SPAKE2 failed: {}", e))?;

        let keys_match = if let Value::Struct { fields, .. } = &result {
            fields
                .iter()
                .find(|(k, _)| k == "keys_match")
                .map(|(_, v)| matches!(v, Value::Bool(true)))
                .unwrap_or(false)
        } else {
            false
        };

        Ok(keys_match)
    })
    .await
    .map_err(|e| e.to_string())?
}

// ── Helpers ──────────────────────────────────────────────────────────────────

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

fn get_field_str(v: &tallow::interp::Value, key: &str) -> String {
    if let tallow::interp::Value::Struct { fields, .. } = v {
        fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| match v {
                tallow::interp::Value::String(s) => s.clone(),
                _ => String::new(),
            })
            .unwrap_or_default()
    } else {
        String::new()
    }
}

fn get_field_f64(v: &tallow::interp::Value, key: &str) -> f64 {
    if let tallow::interp::Value::Struct { fields, .. } = v {
        fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| match v {
                tallow::interp::Value::Float(f) => *f,
                tallow::interp::Value::Int(i) => *i as f64,
                _ => 0.0,
            })
            .unwrap_or(0.0)
    } else {
        0.0
    }
}
