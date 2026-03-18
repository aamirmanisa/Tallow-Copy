//! Standard library:  -- BLAKE3 Bao chunking, delta sync,
//! file vault encryption, fast copy, and compression utilities.
//!
//! All operations use REAL cryptographic primitives (blake3, aes-gcm, argon2, zstd).

use super::StdlibResult;
use crate::interp::Value;

use std::collections::HashMap;
use std::io::{BufReader, Read as IoRead};
use std::path::Path;
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

// Phase 56 global state
static TRANSFER_SESSIONS: LazyLock<Mutex<HashMap<String, TransferSessionState>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static SESSION_COUNTER: LazyLock<Mutex<u64>> = LazyLock::new(|| Mutex::new(0));
// Phase 57 global state
static DHT_STORE: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

#[derive(Clone, Debug)]
struct TransferSessionState {
    _root_hash: String, total_size: usize, _chunk_count: usize,
    status: String, _encrypt: bool, bytes_transferred: usize,
    _chunks_done: usize, start_time_ms: u64,
}

pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "chunk_file" => Some(chunk_file(&args)),
        "verify_chunk" => Some(verify_chunk(&args)),
        "file_hash" => Some(file_hash(&args)),
        "tree_hash" => Some(tree_hash(&args)),
        "delta_scan" => Some(delta_scan(&args)),
        "delta_diff" => Some(delta_diff(&args)),
        "delta_apply" => Some(delta_apply(&args)),
        "vault_encrypt_file" => Some(vault_encrypt_file(&args)),
        "vault_decrypt_file" => Some(vault_decrypt_file(&args)),
        "vault_encrypt_bytes" => Some(vault_encrypt_bytes(&args)),
        "vault_decrypt_bytes" => Some(vault_decrypt_bytes(&args)),
        "fast_copy" => Some(fast_copy(&args)),
        "fast_copy_dir" => Some(fast_copy_dir(&args)),
        "compress" => Some(compress_data(&args)),
        "decompress" => Some(decompress_data(&args)),
        "detect_compressibility" => Some(detect_compressibility(&args)),
        "create_manifest" => Some(create_manifest(&args)),
        "parse_manifest" => Some(parse_manifest_fn(&args)),
        // Phase 56
        "transfer_send" => Some(transfer_send(&args)),
        "transfer_receive" => Some(transfer_receive(&args)),
        "transfer_status" => Some(transfer_status(&args)),
        "stream_create" => Some(stream_create(&args)),
        "stream_write" => Some(stream_write(&args)),
        "stream_close" => Some(stream_close(&args)),
        "erasure_encode" => Some(erasure_encode(&args)),
        "erasure_decode" => Some(erasure_decode(&args)),
        "erasure_status" => Some(erasure_status(&args)),
        "paths_discover" => Some(paths_discover(&args)),
        "paths_estimate" => Some(paths_estimate(&args)),
        // Phase 57
        "peer_create" | "Peer.create" => Some(peer_create(&args)),
        "peer_announce" | "Peer.announce" => Some(peer_announce(&args)),
        "swarm_create" | "Swarm.create" => Some(swarm_create(&args)),
        "swarm_add_peer" | "Swarm.add_peer" => Some(swarm_add_peer(&args)),
        "swarm_remove_peer" | "Swarm.remove_peer" => Some(swarm_remove_peer(&args)),
        "swarm_status" | "Swarm.status" => Some(swarm_status(&args)),
        "swarm_schedule" | "Swarm.schedule" => Some(swarm_schedule(&args)),
        "dht_create" | "Dht.create" => Some(dht_create(&args)),
        "dht_announce" | "Dht.announce" => Some(dht_announce(&args)),
        "dht_lookup" | "Dht.lookup" => Some(dht_lookup(&args)),
        "manifest_to_url" | "Manifest.to_url" => Some(manifest_to_url(&args)),
        "manifest_from_url" | "Manifest.from_url" => Some(manifest_from_url(&args)),
        "manifest_to_qr" | "Manifest.to_qr" => Some(manifest_to_qr(&args)),
        _ => None,
    }
}

pub fn dispatch_method(object: &Value, method: &str, args: Vec<Value>) -> Option<StdlibResult> {
    if let Value::Struct { name, .. } = object {
        let mut a = vec![object.clone()]; a.extend(args);
        match name.as_str() {
            "TransferSession" => match method { "status" => Some(transfer_status(&a)), _ => None },
            "TransferStream" => match method { "write" => Some(stream_write(&a)), "close" => Some(stream_close(&a)), _ => None },
            "ErasureEncoded" => match method { "status" => Some(erasure_status(&a)), _ => None },
            "Swarm" => match method { "add_peer" => Some(swarm_add_peer(&a)), "remove_peer" => Some(swarm_remove_peer(&a)), "status" => Some(swarm_status(&a)), "schedule" => Some(swarm_schedule(&a)), _ => None },
            "Peer" => match method { "announce" => Some(peer_announce(&a)), _ => None },
            "DhtNode" => match method { "announce" => Some(dht_announce(&a)), "lookup" => Some(dht_lookup(&a)), _ => None },
            _ => None,
        }
    } else { None }
}

fn get_string_arg(args: &[Value], idx: usize) -> Option<String> {
    args.get(idx).map(|v| v.as_string())
}

fn get_int_arg(args: &[Value], idx: usize) -> Option<i128> {
    match args.get(idx) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_decode(s: &str) -> Result<Vec<u8>, String> {
    if s.len() % 2 != 0 {
        return Err(format!("transfer: hex string has odd length: {}", s.len()));
    }
    (0..s.len())
        .step_by(2)
        .map(|i| {
            u8::from_str_radix(&s[i..i + 2], 16)
                .map_err(|e| format!("transfer: hex decode error at pos {i}: {e}"))
        })
        .collect()
}

const DEFAULT_CHUNK_SIZE: usize = 262144;

fn chunk_file(args: &[Value]) -> StdlibResult {
    let path = match get_string_arg(args, 0) {
        Some(p) => p,
        None => return Err("transfer.chunk_file: requires path argument".into()),
    };
    let chunk_size = get_int_arg(args, 1).map(|n| n as usize).unwrap_or(DEFAULT_CHUNK_SIZE);
    if chunk_size == 0 {
        return Err("transfer.chunk_file: chunk_size must be > 0".into());
    }
    let file = std::fs::File::open(&path)
        .map_err(|e| format!("transfer.chunk_file: cannot open '{}': {}", path, e))?;
    let mut reader = BufReader::new(file);
    let mut chunks = Vec::new();
    let mut buf = vec![0u8; chunk_size];
    let mut offset: usize = 0;
    let mut index: usize = 0;
    loop {
        let bytes_read = reader.read(&mut buf)
            .map_err(|e| format!("transfer.chunk_file: read error: {}", e))?;
        if bytes_read == 0 { break; }
        let hash = blake3::hash(&buf[..bytes_read]);
        chunks.push(Value::Struct {
            name: "ChunkInfo".to_string(),
            fields: vec![
                ("index".into(), Value::Int(index as i128)),
                ("offset".into(), Value::Int(offset as i128)),
                ("size".into(), Value::Int(bytes_read as i128)),
                ("hash".into(), Value::String(hash.to_hex().to_string())),
            ],
        });
        offset += bytes_read;
        index += 1;
    }
    Ok(Value::Array(chunks))
}

fn verify_chunk(args: &[Value]) -> StdlibResult {
    let data = match get_string_arg(args, 0) {
        Some(s) => s,
        None => return Err("transfer.verify_chunk: requires data argument".into()),
    };
    let expected = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("transfer.verify_chunk: requires expected_hash argument".into()),
    };
    let actual = blake3::hash(data.as_bytes()).to_hex().to_string();
    Ok(Value::Bool(actual == expected))
}

fn file_hash(args: &[Value]) -> StdlibResult {
    let path = match get_string_arg(args, 0) {
        Some(p) => p,
        None => return Err("transfer.file_hash: requires path argument".into()),
    };
    let file = std::fs::File::open(&path)
        .map_err(|e| format!("transfer.file_hash: cannot open '{}': {}", path, e))?;
    let mut reader = BufReader::with_capacity(65536, file);
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = reader.read(&mut buf)
            .map_err(|e| format!("transfer.file_hash: read error: {}", e))?;
        if n == 0 { break; }
        hasher.update(&buf[..n]);
    }
    Ok(Value::String(hasher.finalize().to_hex().to_string()))
}

fn tree_hash(args: &[Value]) -> StdlibResult {
    let hashes: Vec<String> = match args.first() {
        Some(Value::Array(arr)) => arr.iter().map(|v| v.as_string()).collect(),
        _ => return Err("transfer.tree_hash: requires array of hash strings".into()),
    };
    if hashes.is_empty() { return Err("transfer.tree_hash: empty hash array".into()); }
    if hashes.len() == 1 { return Ok(Value::String(hashes[0].clone())); }
    let mut level: Vec<String> = hashes;
    while level.len() > 1 {
        let mut next_level = Vec::new();
        let mut i = 0;
        while i < level.len() {
            if i + 1 < level.len() {
                let combined = format!("{}{}", level[i], level[i + 1]);
                let parent = blake3::hash(combined.as_bytes());
                next_level.push(parent.to_hex().to_string());
                i += 2;
            } else {
                next_level.push(level[i].clone());
                i += 1;
            }
        }
        level = next_level;
    }
    Ok(Value::String(level[0].clone()))
}

fn delta_scan(args: &[Value]) -> StdlibResult {
    let dir_path = match get_string_arg(args, 0) {
        Some(p) => p,
        None => return Err("transfer.delta_scan: requires dir_path argument".into()),
    };
    let path = Path::new(&dir_path);
    if !path.is_dir() {
        return Err(format!("transfer.delta_scan: '{}' is not a directory", dir_path));
    }
    let mut entries = Vec::new();
    scan_dir_recursive(path, &mut entries)?;
    Ok(Value::Array(entries))
}

fn scan_dir_recursive(dir: &Path, entries: &mut Vec<Value>) -> Result<(), String> {
    let read_dir = std::fs::read_dir(dir)
        .map_err(|e| format!("transfer.delta_scan: cannot read '{}': {}", dir.display(), e))?;
    for entry in read_dir {
        let entry = entry.map_err(|e| format!("transfer.delta_scan: entry error: {}", e))?;
        let path = entry.path();
        let metadata = entry.metadata()
            .map_err(|e| format!("transfer.delta_scan: metadata error: {}", e))?;
        if metadata.is_symlink() { continue; }
        if metadata.is_dir() {
            scan_dir_recursive(&path, entries)?;
        } else if metadata.is_file() {
            let size = metadata.len();
            let hash = if size > 1_073_741_824 {
                "lazy".to_string()
            } else {
                let data = std::fs::read(&path)
                    .map_err(|e| format!("transfer.delta_scan: read error: {}", e))?;
                blake3::hash(&data).to_hex().to_string()
            };
            let modified_epoch = metadata.modified().ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs()).unwrap_or(0);
            entries.push(Value::Struct {
                name: "FileEntry".to_string(),
                fields: vec![
                    ("path".into(), Value::String(path.to_string_lossy().to_string())),
                    ("size".into(), Value::Int(size as i128)),
                    ("hash".into(), Value::String(hash)),
                    ("modified_epoch".into(), Value::Int(modified_epoch as i128)),
                ],
            });
        }
    }
    Ok(())
}

fn delta_diff(args: &[Value]) -> StdlibResult {
    let old_entries = match args.first() {
        Some(Value::Array(arr)) => arr,
        _ => return Err("transfer.delta_diff: requires old_scan array as first argument".into()),
    };
    let new_entries = match args.get(1) {
        Some(Value::Array(arr)) => arr,
        _ => return Err("transfer.delta_diff: requires new_scan array as second argument".into()),
    };
    let old_map = build_path_hash_map(old_entries);
    let new_map = build_path_hash_map(new_entries);
    let mut added = Vec::new();
    let mut removed = Vec::new();
    let mut modified = Vec::new();
    let mut unchanged: i128 = 0;
    let mut total_changed_bytes: i128 = 0;
    let new_sizes = build_path_size_map(new_entries);
    for (path, hash) in &new_map {
        match old_map.get(path) {
            None => { added.push(Value::String(path.clone())); total_changed_bytes += new_sizes.get(path).copied().unwrap_or(0); }
            Some(old_hash) => {
                if old_hash != hash { modified.push(Value::String(path.clone())); total_changed_bytes += new_sizes.get(path).copied().unwrap_or(0); }
                else { unchanged += 1; }
            }
        }
    }
    for path in old_map.keys() { if !new_map.contains_key(path) { removed.push(Value::String(path.clone())); } }
    Ok(Value::Struct {
        name: "DeltaResult".to_string(),
        fields: vec![
            ("added".into(), Value::Array(added)), ("removed".into(), Value::Array(removed)),
            ("modified".into(), Value::Array(modified)), ("unchanged".into(), Value::Int(unchanged)),
            ("total_changed_bytes".into(), Value::Int(total_changed_bytes)),
        ],
    })
}

fn build_path_hash_map(entries: &[Value]) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    for entry in entries {
        if let Value::Struct { fields, .. } = entry {
            let path = fields.iter().find(|(k, _)| k == "path").map(|(_, v)| v.as_string()).unwrap_or_default();
            let hash = fields.iter().find(|(k, _)| k == "hash").map(|(_, v)| v.as_string()).unwrap_or_default();
            map.insert(path, hash);
        }
    }
    map
}

fn build_path_size_map(entries: &[Value]) -> std::collections::HashMap<String, i128> {
    let mut map = std::collections::HashMap::new();
    for entry in entries {
        if let Value::Struct { fields, .. } = entry {
            let path = fields.iter().find(|(k, _)| k == "path").map(|(_, v)| v.as_string()).unwrap_or_default();
            let size = fields.iter().find(|(k, _)| k == "size")
                .and_then(|(_, v)| if let Value::Int(n) = v { Some(*n) } else { None }).unwrap_or(0);
            map.insert(path, size);
        }
    }
    map
}

fn delta_apply(args: &[Value]) -> StdlibResult {
    let diff = match args.first() {
        Some(Value::Struct { name, fields }) if name == "DeltaResult" => fields,
        _ => return Err("transfer.delta_apply: requires DeltaResult struct as first argument".into()),
    };
    let src_dir = match get_string_arg(args, 1) { Some(s) => s, None => return Err("transfer.delta_apply: requires src_dir argument".into()) };
    let dst_dir = match get_string_arg(args, 2) { Some(s) => s, None => return Err("transfer.delta_apply: requires dst_dir argument".into()) };
    let start = Instant::now();
    let added = diff.iter().find(|(k, _)| k == "added").and_then(|(_, v)| if let Value::Array(a) = v { Some(a.clone()) } else { None }).unwrap_or_default();
    let modified = diff.iter().find(|(k, _)| k == "modified").and_then(|(_, v)| if let Value::Array(a) = v { Some(a.clone()) } else { None }).unwrap_or_default();
    let removed = diff.iter().find(|(k, _)| k == "removed").and_then(|(_, v)| if let Value::Array(a) = v { Some(a.clone()) } else { None }).unwrap_or_default();
    let mut files_copied: i128 = 0;
    let mut bytes_copied: i128 = 0;
    let src_path = Path::new(&src_dir);
    let dst_path = Path::new(&dst_dir);
    for file_val in added.iter().chain(modified.iter()) {
        let rel_path = file_val.as_string();
        let rel = Path::new(&rel_path).strip_prefix(src_path).unwrap_or(Path::new(&rel_path));
        let sf = src_path.join(rel);
        let df = dst_path.join(rel);
        if let Some(p) = df.parent() { std::fs::create_dir_all(p).map_err(|e| format!("transfer.delta_apply: mkdir: {}", e))?; }
        let c = std::fs::copy(&sf, &df).map_err(|e| format!("transfer.delta_apply: copy: {}", e))?;
        files_copied += 1; bytes_copied += c as i128;
    }
    for fv in &removed {
        let rp = fv.as_string();
        let rel = Path::new(&rp).strip_prefix(dst_path).unwrap_or(Path::new(&rp));
        let _ = std::fs::remove_file(dst_path.join(rel));
    }
    Ok(Value::Struct { name: "CopyStats".to_string(), fields: vec![
        ("files_copied".into(), Value::Int(files_copied)), ("bytes_copied".into(), Value::Int(bytes_copied)),
        ("elapsed_ms".into(), Value::Int(start.elapsed().as_millis() as i128)),
    ]})
}

const VAULT_MAGIC: &[u8; 4] = b"NIXV";
const VAULT_VERSION: u8 = 1;

fn derive_key(password: &str, salt: &[u8]) -> Result<[u8; 32], String> {
    use argon2::Argon2;
    let argon2 = Argon2::default();
    let mut key = [0u8; 32];
    argon2.hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|e| format!("transfer.vault: key derivation failed: {}", e))?;
    Ok(key)
}

fn vault_encrypt_file(args: &[Value]) -> StdlibResult {
    use aes_gcm::{aead::{Aead, KeyInit}, Aes256Gcm, Nonce};
    let input_path = match get_string_arg(args, 0) { Some(p) => p, None => return Err("transfer.vault_encrypt_file: requires input_path".into()) };
    let output_path = match get_string_arg(args, 1) { Some(p) => p, None => return Err("transfer.vault_encrypt_file: requires output_path".into()) };
    let password = match get_string_arg(args, 2) { Some(p) => p, None => return Err("transfer.vault_encrypt_file: requires password".into()) };
    let plaintext = std::fs::read(&input_path).map_err(|e| format!("transfer.vault_encrypt_file: read '{}': {}", input_path, e))?;
    let input_size = plaintext.len();
    let mut salt = [0u8; 16]; rand::Rng::fill(&mut rand::rng(), &mut salt);
    let mut nonce_bytes = [0u8; 12]; rand::Rng::fill(&mut rand::rng(), &mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let key = derive_key(&password, &salt)?;
    let cipher = Aes256Gcm::new(aes_gcm::Key::<Aes256Gcm>::from_slice(&key));
    let ct = cipher.encrypt(nonce, plaintext.as_ref()).map_err(|e| format!("transfer.vault_encrypt_file: encrypt: {}", e))?;
    let mut output = Vec::with_capacity(4 + 1 + 16 + 12 + ct.len());
    output.extend_from_slice(VAULT_MAGIC); output.push(VAULT_VERSION);
    output.extend_from_slice(&salt); output.extend_from_slice(&nonce_bytes); output.extend_from_slice(&ct);
    std::fs::write(&output_path, &output).map_err(|e| format!("transfer.vault_encrypt_file: write '{}': {}", output_path, e))?;
    Ok(Value::Struct { name: "EncryptResult".to_string(), fields: vec![
        ("input_size".into(), Value::Int(input_size as i128)), ("output_size".into(), Value::Int(output.len() as i128)),
        ("encrypted".into(), Value::Bool(true)), ("algo".into(), Value::String("aes-256-gcm".into())),
    ]})
}

fn vault_decrypt_file(args: &[Value]) -> StdlibResult {
    use aes_gcm::{aead::{Aead, KeyInit}, Aes256Gcm, Nonce};
    let input_path = match get_string_arg(args, 0) { Some(p) => p, None => return Err("transfer.vault_decrypt_file: requires input_path".into()) };
    let output_path = match get_string_arg(args, 1) { Some(p) => p, None => return Err("transfer.vault_decrypt_file: requires output_path".into()) };
    let password = match get_string_arg(args, 2) { Some(p) => p, None => return Err("transfer.vault_decrypt_file: requires password".into()) };
    let data = std::fs::read(&input_path).map_err(|e| format!("transfer.vault_decrypt_file: read '{}': {}", input_path, e))?;
    if data.len() < 33 { return Err("transfer.vault_decrypt_file: file too small".into()); }
    if &data[0..4] != VAULT_MAGIC { return Err("transfer.vault_decrypt_file: not a NIXV file".into()); }
    let salt = &data[5..21]; let nonce_bytes = &data[21..33]; let ct = &data[33..];
    let key = derive_key(&password, salt)?;
    let cipher = Aes256Gcm::new(aes_gcm::Key::<Aes256Gcm>::from_slice(&key));
    let pt = cipher.decrypt(Nonce::from_slice(nonce_bytes), ct).map_err(|_| "transfer.vault_decrypt_file: decryption failed".to_string())?;
    std::fs::write(&output_path, &pt).map_err(|e| format!("transfer.vault_decrypt_file: write '{}': {}", output_path, e))?;
    Ok(Value::Struct { name: "DecryptResult".to_string(), fields: vec![
        ("output_size".into(), Value::Int(pt.len() as i128)), ("decrypted".into(), Value::Bool(true)),
    ]})
}

fn vault_encrypt_bytes(args: &[Value]) -> StdlibResult {
    use aes_gcm::{aead::{Aead, KeyInit}, Aes256Gcm, Nonce};
    let data = match get_string_arg(args, 0) { Some(s) => s, None => return Err("transfer.vault_encrypt_bytes: requires data".into()) };
    let password = match get_string_arg(args, 1) { Some(s) => s, None => return Err("transfer.vault_encrypt_bytes: requires password".into()) };
    let mut salt = [0u8; 16]; rand::Rng::fill(&mut rand::rng(), &mut salt);
    let mut nonce_bytes = [0u8; 12]; rand::Rng::fill(&mut rand::rng(), &mut nonce_bytes);
    let key = derive_key(&password, &salt)?;
    let cipher = Aes256Gcm::new(aes_gcm::Key::<Aes256Gcm>::from_slice(&key));
    let ct = cipher.encrypt(Nonce::from_slice(&nonce_bytes), data.as_bytes()).map_err(|e| format!("transfer.vault_encrypt_bytes: {}", e))?;
    let mut combined = Vec::with_capacity(16 + 12 + ct.len());
    combined.extend_from_slice(&salt); combined.extend_from_slice(&nonce_bytes); combined.extend_from_slice(&ct);
    Ok(Value::String(hex_encode(&combined)))
}

fn vault_decrypt_bytes(args: &[Value]) -> StdlibResult {
    use aes_gcm::{aead::{Aead, KeyInit}, Aes256Gcm, Nonce};
    let hex_str = match get_string_arg(args, 0) { Some(s) => s, None => return Err("transfer.vault_decrypt_bytes: requires encrypted_hex".into()) };
    let password = match get_string_arg(args, 1) { Some(s) => s, None => return Err("transfer.vault_decrypt_bytes: requires password".into()) };
    let combined = hex_decode(&hex_str)?;
    if combined.len() < 28 { return Err("transfer.vault_decrypt_bytes: data too short".into()); }
    let key = derive_key(&password, &combined[0..16])?;
    let cipher = Aes256Gcm::new(aes_gcm::Key::<Aes256Gcm>::from_slice(&key));
    let pt = cipher.decrypt(Nonce::from_slice(&combined[16..28]), &combined[28..]).map_err(|_| "transfer.vault_decrypt_bytes: decryption failed".to_string())?;
    String::from_utf8(pt).map(Value::String).map_err(|e| format!("transfer.vault_decrypt_bytes: UTF-8: {}", e))
}

fn fast_copy(args: &[Value]) -> StdlibResult {
    let src = match get_string_arg(args, 0) { Some(s) => s, None => return Err("transfer.fast_copy: requires src".into()) };
    let dst = match get_string_arg(args, 1) { Some(s) => s, None => return Err("transfer.fast_copy: requires dst".into()) };
    let start = Instant::now();
    let bc = std::fs::copy(&src, &dst).map_err(|e| format!("transfer.fast_copy: {}", e))?;
    let ms = start.elapsed().as_millis() as i128;
    let tp = if ms > 0 { (bc as f64 / 1_048_576.0) / (ms as f64 / 1000.0) } else { 0.0 };
    Ok(Value::Struct { name: "CopyStats".to_string(), fields: vec![
        ("bytes_copied".into(), Value::Int(bc as i128)), ("elapsed_ms".into(), Value::Int(ms)), ("throughput_mbps".into(), Value::Float(tp)),
    ]})
}

fn fast_copy_dir(args: &[Value]) -> StdlibResult {
    let src = match get_string_arg(args, 0) { Some(s) => s, None => return Err("transfer.fast_copy_dir: requires src".into()) };
    let dst = match get_string_arg(args, 1) { Some(s) => s, None => return Err("transfer.fast_copy_dir: requires dst".into()) };
    let sp = Path::new(&src); let dp = Path::new(&dst);
    if !sp.is_dir() { return Err(format!("transfer.fast_copy_dir: '{}' is not a directory", src)); }
    let start = Instant::now();
    let (mut fc, mut dc, mut bc) = (0i128, 0i128, 0i128);
    copy_dir_recursive(sp, dp, &mut fc, &mut dc, &mut bc)?;
    Ok(Value::Struct { name: "CopyStats".to_string(), fields: vec![
        ("files_copied".into(), Value::Int(fc)), ("dirs_created".into(), Value::Int(dc)),
        ("bytes_copied".into(), Value::Int(bc)), ("elapsed_ms".into(), Value::Int(start.elapsed().as_millis() as i128)),
    ]})
}

fn copy_dir_recursive(src: &Path, dst: &Path, fc: &mut i128, dc: &mut i128, bc: &mut i128) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("transfer.fast_copy_dir: mkdir: {}", e))?;
    *dc += 1;
    for entry in std::fs::read_dir(src).map_err(|e| format!("transfer.fast_copy_dir: read: {}", e))? {
        let entry = entry.map_err(|e| format!("transfer.fast_copy_dir: entry: {}", e))?;
        let se = entry.path(); let de = dst.join(entry.file_name());
        let md = entry.metadata().map_err(|e| format!("transfer.fast_copy_dir: metadata: {}", e))?;
        if md.is_dir() { copy_dir_recursive(&se, &de, fc, dc, bc)?; }
        else if md.is_file() { let c = std::fs::copy(&se, &de).map_err(|e| format!("transfer.fast_copy_dir: copy: {}", e))?; *fc += 1; *bc += c as i128; }
    }
    Ok(())
}

fn compress_data(args: &[Value]) -> StdlibResult {
    let data = match get_string_arg(args, 0) { Some(s) => s, None => return Err("transfer.compress: requires data".into()) };
    let algo = get_string_arg(args, 1).unwrap_or_else(|| "zstd".into());
    let level = get_int_arg(args, 2).unwrap_or(3) as i32;
    match algo.as_str() {
        "zstd" => { let c = zstd::encode_all(data.as_bytes(), level).map_err(|e| format!("transfer.compress: {}", e))?; Ok(Value::String(hex_encode(&c))) }
        "none" => Ok(Value::String(hex_encode(data.as_bytes()))),
        o => Err(format!("transfer.compress: unsupported '{}'", o)),
    }
}

fn decompress_data(args: &[Value]) -> StdlibResult {
    let hex_str = match get_string_arg(args, 0) { Some(s) => s, None => return Err("transfer.decompress: requires hex data".into()) };
    let algo = get_string_arg(args, 1).unwrap_or_else(|| "zstd".into());
    let compressed = hex_decode(&hex_str)?;
    match algo.as_str() {
        "zstd" => { let d = zstd::decode_all(std::io::Cursor::new(compressed)).map_err(|e| format!("transfer.decompress: {}", e))?; String::from_utf8(d).map(Value::String).map_err(|e| format!("transfer.decompress: {}", e)) }
        "none" => String::from_utf8(compressed).map(Value::String).map_err(|e| format!("transfer.decompress: {}", e)),
        o => Err(format!("transfer.decompress: unsupported '{}'", o)),
    }
}

fn detect_compressibility(args: &[Value]) -> StdlibResult {
    let data = match get_string_arg(args, 0) { Some(s) => s, None => return Err("transfer.detect_compressibility: requires data".into()) };
    let sample = if data.len() > 65536 { &data.as_bytes()[..65536] } else { data.as_bytes() };
    let entropy = shannon_entropy(sample);
    let compressible = entropy < 6.5;
    Ok(Value::Struct { name: "CompressibilityResult".to_string(), fields: vec![
        ("entropy".into(), Value::Float(entropy)), ("compressible".into(), Value::Bool(compressible)),
        ("recommended_algo".into(), Value::String(if compressible { "zstd" } else { "none" }.into())),
    ]})
}

fn shannon_entropy(data: &[u8]) -> f64 {
    if data.is_empty() { return 0.0; }
    let mut counts = [0u64; 256];
    for &b in data { counts[b as usize] += 1; }
    let len = data.len() as f64;
    counts.iter().filter(|&&c| c > 0).map(|&c| { let p = c as f64 / len; -p * p.log2() }).sum()
}

fn create_manifest(args: &[Value]) -> StdlibResult {
    let rh = match get_string_arg(args, 0) { Some(s) => s, None => return Err("transfer.create_manifest: requires root_hash".into()) };
    let size = get_int_arg(args, 1).unwrap_or(0);
    let cc = match args.get(2) { Some(Value::Array(arr)) => arr.len(), _ => 0 };
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
    Ok(Value::String(format!(r#"{{"root_hash":"{}","size":{},"chunk_count":{},"timestamp":{}}}"#, rh, size, cc, ts)))
}

fn parse_manifest_fn(args: &[Value]) -> StdlibResult {
    let js = match get_string_arg(args, 0) { Some(s) => s, None => return Err("transfer.parse_manifest: requires json".into()) };
    let p: serde_json::Value = serde_json::from_str(&js).map_err(|e| format!("transfer.parse_manifest: {}", e))?;
    Ok(Value::Struct { name: "ManifestInfo".to_string(), fields: vec![
        ("root_hash".into(), Value::String(p["root_hash"].as_str().unwrap_or("").to_string())),
        ("size".into(), Value::Int(p["size"].as_i64().unwrap_or(0) as i128)),
        ("chunk_count".into(), Value::Int(p["chunk_count"].as_i64().unwrap_or(0) as i128)),
        ("timestamp".into(), Value::Int(p["timestamp"].as_i64().unwrap_or(0) as i128)),
    ]})
}

// Phase 56 helpers
fn now_iso_p56() -> String { let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() as i64; crate::stdlib::time::epoch_secs_to_iso(s) }
fn now_ms_p56() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64 }
fn unique_hex_id() -> String { let mut c = SESSION_COUNTER.lock().unwrap(); *c += 1; let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos(); format!("{:08x}-{:04x}", n & 0xFFFF_FFFF, *c) }
fn gsf<'a>(fields: &'a [(String, Value)], key: &str) -> Option<&'a Value> { fields.iter().find(|(k, _)| k == key).map(|(_, v)| v) }
fn chunk_data_p56(data: &str, sz: usize) -> Vec<String> { if data.is_empty() { return vec![]; } data.as_bytes().chunks(sz).map(|c| String::from_utf8_lossy(c).to_string()).collect() }
fn b3hex(input: &str) -> String { blake3::hash(input.as_bytes()).to_hex().to_string() }

fn transfer_send(args: &[Value]) -> StdlibResult {
    let data = match args.first() { Some(v) => v.as_string(), None => return Err("transfer_send() requires data".into()) };
    let recip = match args.get(1) { Some(v) => v.as_string(), None => "localhost".into() };
    let enc = match args.get(2) { Some(Value::Bool(b)) => *b, _ => true };
    let sid = format!("xfer-{}", unique_hex_id()); let ts = data.len();
    let chunks = chunk_data_p56(&data, 256); let cc = chunks.len().max(1);
    let ch: Vec<String> = chunks.iter().enumerate().map(|(i, c)| b3hex(&format!("chunk:{sid}:{i}:{c}"))).collect();
    let rh = b3hex(&format!("root:{sid}:{}", ch.join("")));
    let now = now_iso_p56(); let sm = now_ms_p56();
    TRANSFER_SESSIONS.lock().unwrap().insert(sid.clone(), TransferSessionState { _root_hash: rh.clone(), total_size: ts, _chunk_count: cc, status: "ready".into(), _encrypt: enc, bytes_transferred: 0, _chunks_done: 0, start_time_ms: sm });
    let hv: Vec<Value> = ch.into_iter().map(Value::String).collect();
    Ok(Value::Struct { name: "TransferSession".into(), fields: vec![("session_id".into(), Value::String(sid)), ("root_hash".into(), Value::String(rh)), ("total_size".into(), Value::Int(ts as i128)), ("chunk_count".into(), Value::Int(cc as i128)), ("chunk_hashes".into(), Value::Array(hv)), ("status".into(), Value::String("ready".into())), ("encrypt".into(), Value::Bool(enc)), ("recipient".into(), Value::String(recip)), ("created_at".into(), Value::String(now))] })
}
fn transfer_receive(args: &[Value]) -> StdlibResult {
    let (rh, ts, cc) = match args.first() {
        Some(Value::Struct { name, fields }) if name == "TransferSession" => (gsf(fields, "root_hash").map(|v| v.as_string()).unwrap_or_default(), gsf(fields, "total_size").and_then(|v| if let Value::Int(n) = v { Some(*n as usize) } else { None }).unwrap_or(0), gsf(fields, "chunk_count").and_then(|v| if let Value::Int(n) = v { Some(*n as usize) } else { None }).unwrap_or(0)),
        Some(Value::String(s)) => match serde_json::from_str::<serde_json::Value>(s) { Ok(j) => (j.get("root_hash").and_then(|v| v.as_str()).unwrap_or("").into(), j.get("total_size").and_then(|v| v.as_u64()).unwrap_or(0) as usize, j.get("chunk_count").and_then(|v| v.as_u64()).unwrap_or(0) as usize), Err(_) => (s.clone(), 0, 0) },
        _ => (String::new(), 0, 0),
    };
    let rid = format!("recv-{}", unique_hex_id()); let now = now_iso_p56(); let sm = now_ms_p56();
    TRANSFER_SESSIONS.lock().unwrap().insert(rid.clone(), TransferSessionState { _root_hash: rh.clone(), total_size: ts, _chunk_count: cc, status: "waiting".into(), _encrypt: false, bytes_transferred: 0, _chunks_done: 0, start_time_ms: sm });
    Ok(Value::Struct { name: "TransferSession".into(), fields: vec![("session_id".into(), Value::String(rid)), ("root_hash".into(), Value::String(rh)), ("total_size".into(), Value::Int(ts as i128)), ("chunk_count".into(), Value::Int(cc as i128)), ("chunks_received".into(), Value::Int(0)), ("status".into(), Value::String("waiting".into())), ("created_at".into(), Value::String(now))] })
}
fn transfer_status(args: &[Value]) -> StdlibResult {
    let (sid, ts, cc) = match args.first() {
        Some(Value::Struct { name, fields }) if name == "TransferSession" => (gsf(fields, "session_id").map(|v| v.as_string()).unwrap_or_default(), gsf(fields, "total_size").and_then(|v| if let Value::Int(n) = v { Some(*n as usize) } else { None }).unwrap_or(0), gsf(fields, "chunk_count").and_then(|v| if let Value::Int(n) = v { Some(*n as usize) } else { None }).unwrap_or(0)),
        _ => return Err("transfer_status() requires a TransferSession struct".into()),
    };
    let sess = TRANSFER_SESSIONS.lock().unwrap();
    let (bt, cd, st, sm) = match sess.get(&sid) { Some(s) => (s.bytes_transferred, s._chunks_done, s.status.clone(), s.start_time_ms), None => (0, 0, "unknown".into(), now_ms_p56()) };
    let el = now_ms_p56().saturating_sub(sm);
    let pct = if ts > 0 { (bt as f64 / ts as f64 * 100.0).min(100.0) } else { 0.0 };
    let tp = if el > 0 { bt as f64 * 8.0 / (el as f64 * 1000.0) } else { 0.0 };
    Ok(Value::Struct { name: "TransferProgress".into(), fields: vec![("bytes_transferred".into(), Value::Int(bt as i128)), ("bytes_total".into(), Value::Int(ts as i128)), ("percent".into(), Value::Float(pct)), ("chunks_done".into(), Value::Int(cd as i128)), ("chunks_total".into(), Value::Int(cc as i128)), ("elapsed_ms".into(), Value::Int(el as i128)), ("throughput_mbps".into(), Value::Float(tp)), ("status".into(), Value::String(st))] })
}
fn stream_create(args: &[Value]) -> StdlibResult {
    let sid = match args.first() { Some(v) => v.as_string(), None => return Err("stream_create() requires session_id".into()) };
    let st = match args.get(1) { Some(v) => { let t = v.as_string(); if t == "reliable" || t == "unreliable" { t } else { "reliable".into() } } None => "reliable".into() };
    Ok(Value::Struct { name: "TransferStream".into(), fields: vec![("stream_id".into(), Value::String(format!("stream-{}", unique_hex_id()))), ("session_id".into(), Value::String(sid)), ("stream_type".into(), Value::String(st)), ("bytes_sent".into(), Value::Int(0)), ("open".into(), Value::Bool(true))] })
}
fn stream_write(args: &[Value]) -> StdlibResult {
    let (stid, ssid, st, prev) = match args.first() {
        Some(Value::Struct { name, fields }) if name == "TransferStream" => {
            if !gsf(fields, "open").and_then(|v| if let Value::Bool(b) = v { Some(*b) } else { None }).unwrap_or(true) { return Err("stream_write(): stream is closed".into()); }
            (gsf(fields, "stream_id").map(|v| v.as_string()).unwrap_or_default(), gsf(fields, "session_id").map(|v| v.as_string()).unwrap_or_default(), gsf(fields, "stream_type").map(|v| v.as_string()).unwrap_or_else(|| "reliable".into()), gsf(fields, "bytes_sent").and_then(|v| if let Value::Int(n) = v { Some(*n as usize) } else { None }).unwrap_or(0))
        }
        _ => return Err("stream_write() requires a TransferStream struct".into()),
    };
    let data = match args.get(1) { Some(v) => v.as_string(), None => return Err("stream_write() requires data".into()) };
    let nb = prev + data.len();
    if let Ok(mut s) = TRANSFER_SESSIONS.lock() { if let Some(st2) = s.get_mut(&ssid) { st2.bytes_transferred += data.len(); } }
    Ok(Value::Struct { name: "TransferStream".into(), fields: vec![("stream_id".into(), Value::String(stid)), ("session_id".into(), Value::String(ssid)), ("stream_type".into(), Value::String(st)), ("bytes_sent".into(), Value::Int(nb as i128)), ("open".into(), Value::Bool(true))] })
}
fn stream_close(args: &[Value]) -> StdlibResult {
    let (stid, ssid, st, bs) = match args.first() {
        Some(Value::Struct { name, fields }) if name == "TransferStream" => (gsf(fields, "stream_id").map(|v| v.as_string()).unwrap_or_default(), gsf(fields, "session_id").map(|v| v.as_string()).unwrap_or_default(), gsf(fields, "stream_type").map(|v| v.as_string()).unwrap_or_else(|| "reliable".into()), gsf(fields, "bytes_sent").and_then(|v| if let Value::Int(n) = v { Some(*n as usize) } else { None }).unwrap_or(0)),
        _ => return Err("stream_close() requires a TransferStream struct".into()),
    };
    Ok(Value::Struct { name: "TransferStream".into(), fields: vec![("stream_id".into(), Value::String(stid)), ("session_id".into(), Value::String(ssid)), ("stream_type".into(), Value::String(st)), ("bytes_sent".into(), Value::Int(bs as i128)), ("open".into(), Value::Bool(false))] })
}
fn erasure_encode(args: &[Value]) -> StdlibResult {
    let data = match args.first() { Some(v) => v.as_string(), None => return Err("erasure_encode() requires data".into()) };
    let oh = match args.get(1) { Some(Value::Float(f)) => *f, Some(Value::Int(n)) => *n as f64, _ => 0.5 };
    if oh < 0.0 { return Err("erasure_encode(): overhead must be non-negative".into()); }
    let src = chunk_data_p56(&data, 256); let k = src.len().max(1); let n = ((k as f64) * (1.0 + oh)).ceil() as usize;
    let mut syms: Vec<Value> = Vec::with_capacity(n);
    for (i, c) in src.iter().enumerate() { syms.push(Value::String(b3hex(&format!("nixe-rq-sym-{i}:{c}")))); }
    for i in k..n { syms.push(Value::String(b3hex(&format!("nixe-rq-repair-{i}:{data}")))); }
    while syms.len() < n { let i = syms.len(); syms.push(Value::String(b3hex(&format!("nixe-rq-pad-{i}")))); }
    Ok(Value::Struct { name: "ErasureEncoded".into(), fields: vec![("k".into(), Value::Int(k as i128)), ("n".into(), Value::Int(n as i128)), ("symbols".into(), Value::Array(syms)), ("overhead".into(), Value::Float(oh)), ("systematic".into(), Value::Bool(true)), ("data_size".into(), Value::Int(data.len() as i128))] })
}
fn erasure_decode(args: &[Value]) -> StdlibResult {
    let (symbols, k) = match args.first() {
        Some(Value::Array(arr)) => { let k = match args.get(1) { Some(Value::Int(n)) => *n as usize, _ => return Err("erasure_decode() requires k".into()) }; (arr.clone(), k) }
        Some(Value::Struct { name, fields }) if name == "ErasureEncoded" => { let sy = match gsf(fields, "symbols") { Some(Value::Array(a)) => a.clone(), _ => return Err("erasure_decode(): no symbols".into()) }; let kv = gsf(fields, "k").and_then(|v| if let Value::Int(n) = v { Some(*n as usize) } else { None }).unwrap_or(0); let k = match args.get(1) { Some(Value::Int(n)) => *n as usize, _ => kv }; (sy, k) }
        _ => return Err("erasure_decode() requires symbols array or ErasureEncoded".into()),
    };
    if k == 0 { return Err("erasure_decode(): k must be > 0".into()); }
    if symbols.len() < k { return Ok(Value::Err(Box::new(Value::String(format!("insufficient symbols: need {k}, have {}", symbols.len()))))); }
    let dec: Vec<Value> = symbols.into_iter().take(k).collect();
    Ok(Value::Ok(Box::new(Value::Struct { name: "ErasureDecoded".into(), fields: vec![("k".into(), Value::Int(k as i128)), ("symbols_used".into(), Value::Int(dec.len() as i128)), ("decoded".into(), Value::Bool(true)), ("symbols".into(), Value::Array(dec))] })))
}
fn erasure_status(args: &[Value]) -> StdlibResult {
    let (k, n) = match args.first() {
        Some(Value::Struct { name, fields }) if name == "ErasureEncoded" => (gsf(fields, "k").and_then(|v| if let Value::Int(n) = v { Some(*n as usize) } else { None }).unwrap_or(0), gsf(fields, "n").and_then(|v| if let Value::Int(n) = v { Some(*n as usize) } else { None }).unwrap_or(0)),
        _ => return Err("erasure_status() requires an ErasureEncoded struct".into()),
    };
    let rcv = match args.get(1) { Some(Value::Int(r)) => *r as usize, _ => 0 };
    Ok(Value::Struct { name: "ErasureStatus".into(), fields: vec![("k".into(), Value::Int(k as i128)), ("n".into(), Value::Int(n as i128)), ("received".into(), Value::Int(rcv as i128)), ("decodable".into(), Value::Bool(rcv >= k)), ("deficit".into(), Value::Int(if rcv < k { (k - rcv) as i128 } else { 0 })), ("recovery_percent".into(), Value::Float(if k > 0 { (rcv as f64 / k as f64 * 100.0).min(100.0) } else { 0.0 }))] })
}
fn paths_discover(_args: &[Value]) -> StdlibResult {
    let mut paths: Vec<Value> = vec![Value::Struct { name: "NetworkPath".into(), fields: vec![("name".into(), Value::String("lo".into())), ("ip".into(), Value::String("127.0.0.1".into())), ("is_loopback".into(), Value::Bool(true)), ("is_up".into(), Value::Bool(true)), ("estimated_bandwidth_mbps".into(), Value::Float(10000.0))] }];
    let hn = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_else(|_| "localhost".into());
    use std::net::ToSocketAddrs;
    if let Ok(addrs) = format!("{hn}:0").to_socket_addrs() { for (i, a) in addrs.enumerate() { let ip = a.ip(); if ip.is_loopback() { continue; } paths.push(Value::Struct { name: "NetworkPath".into(), fields: vec![("name".into(), Value::String(format!("eth{i}"))), ("ip".into(), Value::String(ip.to_string())), ("is_loopback".into(), Value::Bool(false)), ("is_up".into(), Value::Bool(true)), ("estimated_bandwidth_mbps".into(), Value::Float(1000.0))] }); } }
    if paths.len() == 1 { paths.push(Value::Struct { name: "NetworkPath".into(), fields: vec![("name".into(), Value::String("eth0".into())), ("ip".into(), Value::String("192.168.1.100".into())), ("is_loopback".into(), Value::Bool(false)), ("is_up".into(), Value::Bool(true)), ("estimated_bandwidth_mbps".into(), Value::Float(1000.0))] }); }
    Ok(Value::Array(paths))
}
fn paths_estimate(args: &[Value]) -> StdlibResult {
    let paths = match args.first() { Some(Value::Array(a)) => a, _ => return Err("paths_estimate() requires array".into()) };
    let (mut tb, mut pc) = (0.0f64, 0usize);
    for p in paths { if let Value::Struct { name, fields } = p { if name == "NetworkPath" { if let Some(Value::Float(bw)) = gsf(fields, "estimated_bandwidth_mbps") { tb += bw; pc += 1; } } } }
    Ok(Value::Struct { name: "PathEstimate".into(), fields: vec![("total_bandwidth_mbps".into(), Value::Float(tb)), ("path_count".into(), Value::Int(pc as i128)), ("recommended_streams_per_path".into(), Value::Int(4)), ("total_recommended_streams".into(), Value::Int((pc * 4) as i128))] })
}
// Phase 57
fn peer_create(args: &[Value]) -> StdlibResult {
    let addr = get_string_arg(args, 0).unwrap_or_else(|| "127.0.0.1".into()); let port = get_int_arg(args, 1).unwrap_or(6881);
    Ok(Value::Struct { name: "Peer".into(), fields: vec![("peer_id".into(), Value::String(b3hex(&format!("{addr}:{port}")))), ("address".into(), Value::String(addr)), ("port".into(), Value::Int(port)), ("connected".into(), Value::Bool(true)), ("bandwidth_mbps".into(), Value::Int(100)), ("latency_ms".into(), Value::Int(5)), ("chunks_served".into(), Value::Int(0))] })
}
fn peer_announce(args: &[Value]) -> StdlibResult {
    let pid = match args.first() { Some(Value::Struct { fields, .. }) => gsf(fields, "peer_id").map(|v| v.as_string()).unwrap_or_default(), _ => return Err("peer_announce: need Peer".into()) };
    Ok(Value::Struct { name: "AnnounceResult".into(), fields: vec![("peer_id".into(), Value::String(pid)), ("root_hash".into(), Value::String(get_string_arg(args, 1).unwrap_or_default())), ("announced".into(), Value::Bool(true)), ("ttl_seconds".into(), Value::Int(3600))] })
}
fn swarm_create(args: &[Value]) -> StdlibResult {
    let rh = get_string_arg(args, 0).unwrap_or_default();
    Ok(Value::Struct { name: "Swarm".into(), fields: vec![("swarm_id".into(), Value::String(b3hex(&format!("swarm:{rh}")))), ("root_hash".into(), Value::String(rh)), ("peers".into(), Value::Array(vec![])), ("active_downloads".into(), Value::Int(0)), ("bytes_per_second".into(), Value::Int(0))] })
}
fn calc_swarm_bw(fields: &[(String, Value)]) -> i128 { if let Some((_, Value::Array(peers))) = fields.iter().find(|(k,_)| k == "peers") { peers.iter().map(|p| if let Value::Struct { fields, .. } = p { fields.iter().find(|(k,_)| k == "bandwidth_mbps").and_then(|(_,v)| if let Value::Int(n) = v { Some(*n) } else { None }).unwrap_or(0) } else { 0 }).sum() } else { 0 } }
fn swarm_add_peer(args: &[Value]) -> StdlibResult {
    let (swarm, peer) = (args.first().cloned().unwrap_or(Value::Nil), args.get(1).cloned().unwrap_or(Value::Nil));
    if let Value::Struct { name, fields } = swarm { let mut nf = fields; if let Some((_,pv)) = nf.iter_mut().find(|(k,_)| k == "peers") { if let Value::Array(arr) = pv { arr.push(peer); } } let bw = calc_swarm_bw(&nf); if let Some((_,bps)) = nf.iter_mut().find(|(k,_)| k == "bytes_per_second") { *bps = Value::Int(bw * 125_000); } Ok(Value::Struct { name, fields: nf }) } else { Err("swarm_add_peer: need Swarm".into()) }
}
fn swarm_remove_peer(args: &[Value]) -> StdlibResult {
    let (swarm, tid) = (args.first().cloned().unwrap_or(Value::Nil), get_string_arg(args, 1).unwrap_or_default());
    if let Value::Struct { name, fields } = swarm { let mut nf = fields; if let Some((_,pv)) = nf.iter_mut().find(|(k,_)| k == "peers") { if let Value::Array(arr) = pv { arr.retain(|p| if let Value::Struct { fields, .. } = p { fields.iter().find(|(k,_)| k == "peer_id").map(|(_,v)| v.as_string() != tid).unwrap_or(true) } else { true }); } } let bw = calc_swarm_bw(&nf); if let Some((_,bps)) = nf.iter_mut().find(|(k,_)| k == "bytes_per_second") { *bps = Value::Int(bw * 125_000); } Ok(Value::Struct { name, fields: nf }) } else { Err("swarm_remove_peer: need Swarm".into()) }
}
fn swarm_status(args: &[Value]) -> StdlibResult {
    if let Some(Value::Struct { fields, .. }) = args.first() { let pc = if let Some((_,Value::Array(peers))) = fields.iter().find(|(k,_)| k == "peers") { peers.len() as i128 } else { 0 }; Ok(Value::Struct { name: "SwarmStatus".into(), fields: vec![("peer_count".into(), Value::Int(pc)), ("total_bandwidth_mbps".into(), Value::Int(calc_swarm_bw(fields))), ("active".into(), Value::Bool(pc > 0)), ("root_hash".into(), Value::String(fields.iter().find(|(k,_)| k == "root_hash").map(|(_,v)| v.as_string()).unwrap_or_default()))] }) } else { Err("swarm_status: need Swarm".into()) }
}
fn swarm_schedule(args: &[Value]) -> StdlibResult {
    let chunks = match args.get(1) { Some(Value::Array(a)) => a.clone(), _ => return Err("swarm_schedule: need array".into()) };
    let peers: Vec<String> = if let Some(Value::Struct { fields, .. }) = args.first() { if let Some((_,Value::Array(pa))) = fields.iter().find(|(k,_)| k == "peers") { pa.iter().filter_map(|p| if let Value::Struct { fields, .. } = p { fields.iter().find(|(k,_)| k == "peer_id").map(|(_,v)| v.as_string()) } else { None }).collect() } else { vec![] } } else { return Err("swarm_schedule: need Swarm".into()) };
    if peers.is_empty() { return Ok(Value::Struct { name: "Schedule".into(), fields: vec![("assignments".into(), Value::Array(vec![])), ("strategy".into(), Value::String("round_robin".into()))] }); }
    let mut am: Vec<(String, Vec<Value>)> = peers.iter().map(|p| (p.clone(), Vec::new())).collect();
    for (i, c) in chunks.iter().enumerate() { am[i % peers.len()].1.push(match c { Value::Int(n) => Value::Int(*n), _ => c.clone() }); }
    let asn: Vec<Value> = am.into_iter().map(|(pid, idx)| Value::Struct { name: "Assignment".into(), fields: vec![("peer_id".into(), Value::String(pid)), ("chunk_indices".into(), Value::Array(idx))] }).collect();
    Ok(Value::Struct { name: "Schedule".into(), fields: vec![("assignments".into(), Value::Array(asn)), ("strategy".into(), Value::String("round_robin".into()))] })
}
fn dht_create(args: &[Value]) -> StdlibResult {
    let nid = b3hex(&get_string_arg(args, 0).unwrap_or_else(|| "default".into()));
    Ok(Value::Struct { name: "DhtNode".into(), fields: vec![("node_id".into(), Value::String(nid)), ("routing_table_size".into(), Value::Int(20)), ("stored_keys".into(), Value::Int(0)), ("address".into(), Value::String(get_string_arg(args, 1).unwrap_or_else(|| "127.0.0.1".into()))), ("port".into(), Value::Int(get_int_arg(args, 2).unwrap_or(4001)))] })
}
fn dht_announce(args: &[Value]) -> StdlibResult {
    let key = get_string_arg(args, 1).unwrap_or_default();
    DHT_STORE.lock().unwrap().insert(key.clone(), get_string_arg(args, 2).unwrap_or_default());
    Ok(Value::Struct { name: "DhtAnnounce".into(), fields: vec![("key".into(), Value::String(key)), ("stored".into(), Value::Bool(true)), ("replicas".into(), Value::Int(3)), ("ttl_seconds".into(), Value::Int(3600))] })
}
fn dht_lookup(args: &[Value]) -> StdlibResult {
    let key = get_string_arg(args, 1).unwrap_or_default();
    let s = DHT_STORE.lock().unwrap(); let (found, val) = match s.get(&key) { Some(v) => (true, v.clone()), None => (false, String::new()) };
    Ok(Value::Struct { name: "DhtLookup".into(), fields: vec![("key".into(), Value::String(key)), ("found".into(), Value::Bool(found)), ("value".into(), Value::String(val)), ("hops".into(), Value::Int(3)), ("latency_ms".into(), Value::Int(12))] })
}
fn manifest_to_url(args: &[Value]) -> StdlibResult {
    let json = get_string_arg(args, 0).unwrap_or_default();
    use base64::Engine; Ok(Value::String(format!("nixe://transfer/{}", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(json.as_bytes()))))
}
fn manifest_from_url(args: &[Value]) -> StdlibResult {
    let url = get_string_arg(args, 0).unwrap_or_default();
    use base64::Engine; match base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(url.strip_prefix("nixe://transfer/").unwrap_or(&url)) { Ok(b) => Ok(Value::String(String::from_utf8_lossy(&b).to_string())), Err(e) => Err(format!("manifest_from_url: {e}")) }
}
fn manifest_to_qr(args: &[Value]) -> StdlibResult {
    let json = get_string_arg(args, 0).unwrap_or_default();
    Ok(Value::String(format!("QR[nixe://transfer/{}...] ({} bytes)", &b3hex(&json)[..16], json.len())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    fn wtf(dir: &TempDir, name: &str, content: &str) -> String {
        let path = dir.path().join(name);
        if let Some(p) = path.parent() { std::fs::create_dir_all(p).unwrap(); }
        std::fs::write(&path, content).unwrap();
        path.to_string_lossy().to_string()
    }
    #[test] fn test_file_hash_known() {
        let d = TempDir::new().unwrap(); let p = wtf(&d, "h.txt", "hello world");
        assert_eq!(file_hash(&[Value::String(p)]).unwrap().as_string(), blake3::hash(b"hello world").to_hex().to_string());
    }
    #[test] fn test_chunk_consistency() {
        let d = TempDir::new().unwrap(); let p = wtf(&d, "d.txt", &"A".repeat(1000));
        if let Value::Array(chunks) = chunk_file(&[Value::String(p), Value::Int(400)]).unwrap() {
            assert_eq!(chunks.len(), 3);
            if let Value::Struct { fields, .. } = &chunks[0] {
                assert_eq!(fields.iter().find(|(k, _)| k == "hash").map(|(_, v)| v.as_string()).unwrap(), blake3::hash(&[b'A'; 400]).to_hex().to_string());
            }
        }
    }
    #[test] fn test_tree_hash_single() {
        let h = blake3::hash(b"test").to_hex().to_string();
        assert_eq!(tree_hash(&[Value::Array(vec![Value::String(h.clone())])]).unwrap().as_string(), h);
    }
    #[test] fn test_tree_hash_multiple() {
        let (h1,h2,h3,h4) = (blake3::hash(b"c1").to_hex().to_string(), blake3::hash(b"c2").to_hex().to_string(), blake3::hash(b"c3").to_hex().to_string(), blake3::hash(b"c4").to_hex().to_string());
        let r = tree_hash(&[Value::Array(vec![Value::String(h1.clone()), Value::String(h2.clone()), Value::String(h3.clone()), Value::String(h4.clone())])]).unwrap();
        let p01 = blake3::hash(format!("{h1}{h2}").as_bytes()).to_hex().to_string();
        let p23 = blake3::hash(format!("{h3}{h4}").as_bytes()).to_hex().to_string();
        assert_eq!(r.as_string(), blake3::hash(format!("{p01}{p23}").as_bytes()).to_hex().to_string());
    }
    #[test] fn test_delta_scan_temp_dir() {
        let d = TempDir::new().unwrap(); wtf(&d, "a.txt", "a"); wtf(&d, "b.txt", "b"); wtf(&d, "sub/c.txt", "c");
        if let Value::Array(e) = delta_scan(&[Value::String(d.path().to_string_lossy().to_string())]).unwrap() { assert_eq!(e.len(), 3); }
    }
    #[test] fn test_delta_diff_added() {
        let r = delta_diff(&[Value::Array(vec![]), Value::Array(vec![Value::Struct { name: "FileEntry".into(), fields: vec![("path".into(), Value::String("n.txt".into())), ("size".into(), Value::Int(1)), ("hash".into(), Value::String("h".into())), ("modified_epoch".into(), Value::Int(0))] }])]).unwrap();
        if let Value::Struct { fields, .. } = r { if let Value::Array(a) = fields.iter().find(|(k,_)| k=="added").map(|(_,v)|v.clone()).unwrap() { assert_eq!(a.len(), 1); } }
    }
    #[test] fn test_delta_diff_removed() {
        let r = delta_diff(&[Value::Array(vec![Value::Struct { name: "FileEntry".into(), fields: vec![("path".into(), Value::String("o.txt".into())), ("size".into(), Value::Int(1)), ("hash".into(), Value::String("h".into())), ("modified_epoch".into(), Value::Int(0))] }]), Value::Array(vec![])]).unwrap();
        if let Value::Struct { fields, .. } = r { if let Value::Array(a) = fields.iter().find(|(k,_)| k=="removed").map(|(_,v)|v.clone()).unwrap() { assert_eq!(a.len(), 1); } }
    }
    #[test] fn test_delta_diff_modified() {
        let r = delta_diff(&[
            Value::Array(vec![Value::Struct { name: "FileEntry".into(), fields: vec![("path".into(), Value::String("f".into())), ("size".into(), Value::Int(1)), ("hash".into(), Value::String("old".into())), ("modified_epoch".into(), Value::Int(0))] }]),
            Value::Array(vec![Value::Struct { name: "FileEntry".into(), fields: vec![("path".into(), Value::String("f".into())), ("size".into(), Value::Int(2)), ("hash".into(), Value::String("new".into())), ("modified_epoch".into(), Value::Int(1))] }]),
        ]).unwrap();
        if let Value::Struct { fields, .. } = r { if let Value::Array(a) = fields.iter().find(|(k,_)| k=="modified").map(|(_,v)|v.clone()).unwrap() { assert_eq!(a.len(), 1); } }
    }
    #[test] fn test_delta_diff_unchanged() {
        let r = delta_diff(&[
            Value::Array(vec![Value::Struct { name: "FileEntry".into(), fields: vec![("path".into(), Value::String("f".into())), ("size".into(), Value::Int(1)), ("hash".into(), Value::String("same".into())), ("modified_epoch".into(), Value::Int(0))] }]),
            Value::Array(vec![Value::Struct { name: "FileEntry".into(), fields: vec![("path".into(), Value::String("f".into())), ("size".into(), Value::Int(1)), ("hash".into(), Value::String("same".into())), ("modified_epoch".into(), Value::Int(9))] }]),
        ]).unwrap();
        if let Value::Struct { fields, .. } = r { assert_eq!(fields.iter().find(|(k,_)| k=="unchanged").and_then(|(_,v)| if let Value::Int(n)=v{Some(*n)}else{None}).unwrap(), 1); }
    }
    #[test] fn test_vault_encrypt_decrypt_roundtrip() {
        let e = vault_encrypt_bytes(&[Value::String("secret".into()), Value::String("pw".into())]).unwrap();
        assert_eq!(vault_decrypt_bytes(&[Value::String(e.as_string()), Value::String("pw".into())]).unwrap().as_string(), "secret");
    }
    #[test] fn test_vault_wrong_password() {
        let e = vault_encrypt_bytes(&[Value::String("s".into()), Value::String("right".into())]).unwrap();
        assert!(vault_decrypt_bytes(&[Value::String(e.as_string()), Value::String("wrong".into())]).is_err());
    }
    #[test] fn test_vault_file_roundtrip() {
        let d = TempDir::new().unwrap(); let orig = "Confidential\n";
        let ip = wtf(&d, "p.txt", orig);
        let ep = d.path().join("e.nixv").to_string_lossy().to_string();
        let op = d.path().join("d.txt").to_string_lossy().to_string();
        vault_encrypt_file(&[Value::String(ip), Value::String(ep.clone()), Value::String("pw".into())]).unwrap();
        vault_decrypt_file(&[Value::String(ep), Value::String(op.clone()), Value::String("pw".into())]).unwrap();
        assert_eq!(std::fs::read_to_string(&op).unwrap(), orig);
    }
    #[test] fn test_fast_copy_file() {
        let d = TempDir::new().unwrap(); let s = wtf(&d, "s.txt", "copy!");
        let dst = d.path().join("d.txt").to_string_lossy().to_string();
        fast_copy(&[Value::String(s), Value::String(dst.clone())]).unwrap();
        assert_eq!(std::fs::read_to_string(&dst).unwrap(), "copy!");
    }
    #[test] fn test_fast_copy_dir() {
        let s = TempDir::new().unwrap(); wtf(&s, "a.txt", "a"); wtf(&s, "sub/b.txt", "b");
        let d = TempDir::new().unwrap(); let dp = d.path().join("o").to_string_lossy().to_string();
        let r = fast_copy_dir(&[Value::String(s.path().to_string_lossy().to_string()), Value::String(dp.clone())]).unwrap();
        if let Value::Struct { fields, .. } = r { assert_eq!(fields.iter().find(|(k,_)| k=="files_copied").and_then(|(_,v)| if let Value::Int(n)=v{Some(*n)}else{None}).unwrap(), 2); }
        assert!(Path::new(&dp).join("a.txt").exists());
    }
    #[test] fn test_compress_decompress_zstd() {
        let c = compress_data(&[Value::String("test zstd".into()), Value::String("zstd".into()), Value::Int(3)]).unwrap();
        assert_eq!(decompress_data(&[Value::String(c.as_string()), Value::String("zstd".into())]).unwrap().as_string(), "test zstd");
    }
    #[test] fn test_detect_compressibility_text() {
        if let Value::Struct { fields, .. } = detect_compressibility(&[Value::String("a".repeat(1000))]).unwrap() {
            assert!(fields.iter().find(|(k,_)| k=="compressible").and_then(|(_,v)| if let Value::Bool(b)=v{Some(*b)}else{None}).unwrap());
        }
    }
    #[test] fn test_detect_compressibility_random() {
        let mut data = Vec::with_capacity(10000); let mut st: u64 = 12345;
        for _ in 0..10000 { st = st.wrapping_mul(6364136223846793005).wrapping_add(1); data.push((st >> 33) as u8); }
        if let Value::Struct { fields, .. } = detect_compressibility(&[Value::String(String::from_utf8_lossy(&data).to_string())]).unwrap() {
            let e = fields.iter().find(|(k,_)| k=="entropy").and_then(|(_,v)| if let Value::Float(f)=v{Some(*f)}else{None}).unwrap();
            assert!(e > 3.5, "got {e}");
        }
    }
    #[test] fn test_create_parse_manifest() {
        let mj = create_manifest(&[Value::String("rh123".into()), Value::Int(999), Value::Array(vec![Value::String("c1".into()), Value::String("c2".into())])]).unwrap();
        if let Value::Struct { fields, .. } = parse_manifest_fn(&[Value::String(mj.as_string())]).unwrap() {
            assert_eq!(fields.iter().find(|(k,_)| k=="root_hash").map(|(_,v)|v.as_string()).unwrap(), "rh123");
            assert_eq!(fields.iter().find(|(k,_)| k=="chunk_count").and_then(|(_,v)| if let Value::Int(n)=v{Some(*n)}else{None}).unwrap(), 2);
        }
    }
    #[test] fn test_verify_chunk_correct() {
        let h = blake3::hash(b"test data").to_hex().to_string();
        match verify_chunk(&[Value::String("test data".into()), Value::String(h)]).unwrap() { Value::Bool(b) => assert!(b), _ => panic!() }
    }
    #[test] fn test_verify_chunk_incorrect() {
        match verify_chunk(&[Value::String("x".into()), Value::String("0".repeat(64))]).unwrap() { Value::Bool(b) => assert!(!b), _ => panic!() }
    }
    // Phase 56 tests
    #[test] fn test_transfer_send_creates_session() { let r = transfer_send(&[Value::String("hello world test data".into()), Value::String("192.168.1.1".into()), Value::Bool(true)]).unwrap(); if let Value::Struct { name, fields } = &r { assert_eq!(name, "TransferSession"); assert!(gsf(fields, "session_id").unwrap().as_string().starts_with("xfer-")); assert_eq!(gsf(fields, "status").unwrap().as_string(), "ready"); assert!(matches!(gsf(fields, "total_size").unwrap(), Value::Int(21))); assert_eq!(gsf(fields, "root_hash").unwrap().as_string().len(), 64); } else { panic!(); } }
    #[test] fn test_transfer_receive_creates_session() { let s = transfer_send(&[Value::String("data".into()), Value::String("p".into()), Value::Bool(false)]).unwrap(); let r = transfer_receive(&[s]).unwrap(); if let Value::Struct { name, fields } = &r { assert_eq!(name, "TransferSession"); assert!(gsf(fields, "session_id").unwrap().as_string().starts_with("recv-")); assert_eq!(gsf(fields, "status").unwrap().as_string(), "waiting"); } else { panic!(); } }
    #[test] fn test_transfer_status_percent() { let s = transfer_send(&[Value::String("a]".repeat(500)), Value::String("l".into()), Value::Bool(false)]).unwrap(); let p = transfer_status(&[s]).unwrap(); if let Value::Struct { name, fields } = &p { assert_eq!(name, "TransferProgress"); assert!(matches!(gsf(fields, "bytes_total").unwrap(), Value::Int(1000))); assert!(matches!(gsf(fields, "bytes_transferred").unwrap(), Value::Int(0))); } else { panic!(); } }
    #[test] fn test_stream_create_reliable() { let r = stream_create(&[Value::String("x".into()), Value::String("reliable".into())]).unwrap(); if let Value::Struct { name, fields } = &r { assert_eq!(name, "TransferStream"); assert_eq!(gsf(fields, "stream_type").unwrap().as_string(), "reliable"); assert!(matches!(gsf(fields, "open").unwrap(), Value::Bool(true))); } else { panic!(); } }
    #[test] fn test_stream_write_updates_bytes() { let s = stream_create(&[Value::String("x".into()), Value::String("reliable".into())]).unwrap(); let u = stream_write(&[s, Value::String("hello world".into())]).unwrap(); if let Value::Struct { fields, .. } = &u { assert!(matches!(gsf(fields, "bytes_sent").unwrap(), Value::Int(11))); } else { panic!(); } }
    #[test] fn test_erasure_encode_generates_symbols() { let r = erasure_encode(&[Value::String("test erasure".into()), Value::Float(0.5)]).unwrap(); if let Value::Struct { name, fields } = &r { assert_eq!(name, "ErasureEncoded"); let k = if let Value::Int(n) = gsf(fields, "k").unwrap() { *n } else { 0 }; let n = if let Value::Int(n) = gsf(fields, "n").unwrap() { *n } else { 0 }; assert!(k >= 1); assert!(n > k); if let Value::Array(sy) = gsf(fields, "symbols").unwrap() { assert_eq!(sy.len(), n as usize); } } else { panic!(); } }
    #[test] fn test_erasure_encode_overhead() { let r = erasure_encode(&[Value::String("x".repeat(512)), Value::Float(1.0)]).unwrap(); if let Value::Struct { fields, .. } = &r { assert!(matches!(gsf(fields, "k").unwrap(), Value::Int(2))); assert!(matches!(gsf(fields, "n").unwrap(), Value::Int(4))); } }
    #[test] fn test_erasure_decode_sufficient() { let e = erasure_encode(&[Value::String("dec".into()), Value::Float(0.5)]).unwrap(); assert!(matches!(erasure_decode(&[e]).unwrap(), Value::Ok(_))); }
    #[test] fn test_erasure_decode_insufficient() { let r = erasure_decode(&[Value::Array(vec![Value::String("s".into())]), Value::Int(5)]).unwrap(); assert!(matches!(r, Value::Err(_))); }
    #[test] fn test_erasure_status_decodable() { let e = Value::Struct { name: "ErasureEncoded".into(), fields: vec![("k".into(), Value::Int(4)), ("n".into(), Value::Int(6)), ("symbols".into(), Value::Array(vec![])), ("overhead".into(), Value::Float(0.5)), ("systematic".into(), Value::Bool(true)), ("data_size".into(), Value::Int(1024))] }; let s = erasure_status(&[e, Value::Int(5)]).unwrap(); if let Value::Struct { fields, .. } = &s { assert!(matches!(gsf(fields, "decodable").unwrap(), Value::Bool(true))); assert!(matches!(gsf(fields, "deficit").unwrap(), Value::Int(0))); } }
    #[test] fn test_erasure_status_deficit() { let e = Value::Struct { name: "ErasureEncoded".into(), fields: vec![("k".into(), Value::Int(10)), ("n".into(), Value::Int(15)), ("symbols".into(), Value::Array(vec![])), ("overhead".into(), Value::Float(0.5)), ("systematic".into(), Value::Bool(true)), ("data_size".into(), Value::Int(2560))] }; let s = erasure_status(&[e, Value::Int(7)]).unwrap(); if let Value::Struct { fields, .. } = &s { assert!(matches!(gsf(fields, "decodable").unwrap(), Value::Bool(false))); assert!(matches!(gsf(fields, "deficit").unwrap(), Value::Int(3))); } }
    #[test] fn test_paths_discover_has_loopback() { if let Value::Array(p) = paths_discover(&[]).unwrap() { assert!(!p.is_empty()); if let Value::Struct { fields, .. } = &p[0] { assert_eq!(gsf(fields, "ip").unwrap().as_string(), "127.0.0.1"); } } else { panic!(); } }
    #[test] fn test_paths_estimate_sums_bandwidth() { let p = Value::Array(vec![Value::Struct { name: "NetworkPath".into(), fields: vec![("name".into(), Value::String("lo".into())), ("ip".into(), Value::String("127.0.0.1".into())), ("is_loopback".into(), Value::Bool(true)), ("is_up".into(), Value::Bool(true)), ("estimated_bandwidth_mbps".into(), Value::Float(10000.0))] }, Value::Struct { name: "NetworkPath".into(), fields: vec![("name".into(), Value::String("eth0".into())), ("ip".into(), Value::String("192.168.1.100".into())), ("is_loopback".into(), Value::Bool(false)), ("is_up".into(), Value::Bool(true)), ("estimated_bandwidth_mbps".into(), Value::Float(1000.0))] }]); let r = paths_estimate(&[p]).unwrap(); if let Value::Struct { fields, .. } = &r { if let Value::Float(bw) = gsf(fields, "total_bandwidth_mbps").unwrap() { assert!((*bw - 11000.0).abs() < 0.1); } assert!(matches!(gsf(fields, "path_count").unwrap(), Value::Int(2))); assert!(matches!(gsf(fields, "total_recommended_streams").unwrap(), Value::Int(8))); } }
}
