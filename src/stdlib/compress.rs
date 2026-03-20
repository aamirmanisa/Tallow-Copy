//! Standard library: `tallow.compress` -- gzip/zstd/brotli compression.

use super::StdlibResult;
use crate::interp::Value;

use base64::Engine;
use std::io::{Read as IoRead, Write as IoWrite};

/// Dispatch a `tallow.compress.*` function call.
///
/// Intercepts ALL compress functions with real implementations.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "gzip" | "deflate" => Some(compress_gzip(args)),
        "gunzip" | "inflate" => Some(decompress_gzip(args)),
        "zstd" => Some(compress_zstd(args)),
        "unzstd" => Some(decompress_zstd(args)),
        "brotli" => Some(compress_brotli(args)),
        "unbrotli" => Some(decompress_brotli(args)),
        _ => None,
    }
}

/// Dispatch a method call on a `tallow.compress` object.
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

fn b64_encode(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn b64_decode(s: &str) -> Result<Vec<u8>, String> {
    base64::engine::general_purpose::STANDARD
        .decode(s.as_bytes())
        .map_err(|e| format!("compress: base64 decode error: {e}"))
}

fn extract_string_arg(args: &[Value], fn_name: &str) -> Result<String, String> {
    args.first()
        .map(|v| v.as_string())
        .ok_or_else(|| format!("{fn_name} requires a string argument"))
}

// ── gzip ──

fn compress_gzip(args: Vec<Value>) -> StdlibResult {
    let data = extract_string_arg(&args, "compress.gzip")?;
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder
        .write_all(data.as_bytes())
        .map_err(|e| format!("compress.gzip: {e}"))?;
    let compressed = encoder.finish().map_err(|e| format!("compress.gzip: {e}"))?;
    Ok(Value::String(b64_encode(&compressed)))
}

fn decompress_gzip(args: Vec<Value>) -> StdlibResult {
    let encoded = extract_string_arg(&args, "compress.gunzip")?;
    let compressed = b64_decode(&encoded)?;
    let mut decoder = flate2::read::GzDecoder::new(&compressed[..]);
    let mut result = String::new();
    decoder
        .read_to_string(&mut result)
        .map_err(|e| format!("compress.gunzip: {e}"))?;
    Ok(Value::String(result))
}

// ── zstd ──

fn compress_zstd(args: Vec<Value>) -> StdlibResult {
    let data = extract_string_arg(&args, "compress.zstd")?;
    let compressed =
        zstd::encode_all(data.as_bytes(), 3).map_err(|e| format!("compress.zstd: {e}"))?;
    Ok(Value::String(b64_encode(&compressed)))
}

fn decompress_zstd(args: Vec<Value>) -> StdlibResult {
    let encoded = extract_string_arg(&args, "compress.unzstd")?;
    let compressed = b64_decode(&encoded)?;
    let decompressed = zstd::decode_all(std::io::Cursor::new(compressed))
        .map_err(|e| format!("compress.unzstd: {e}"))?;
    String::from_utf8(decompressed)
        .map(Value::String)
        .map_err(|e| format!("compress.unzstd: invalid UTF-8: {e}"))
}

// ── brotli ──

fn compress_brotli(args: Vec<Value>) -> StdlibResult {
    let data = extract_string_arg(&args, "compress.brotli")?;
    let mut compressed = Vec::new();
    {
        let mut writer = brotli::CompressorWriter::new(&mut compressed, 4096, 6, 22);
        writer
            .write_all(data.as_bytes())
            .map_err(|e| format!("compress.brotli: {e}"))?;
        // flush on drop
    }
    Ok(Value::String(b64_encode(&compressed)))
}

fn decompress_brotli(args: Vec<Value>) -> StdlibResult {
    let encoded = extract_string_arg(&args, "compress.unbrotli")?;
    let compressed = b64_decode(&encoded)?;
    let mut decompressed = Vec::new();
    let mut reader = brotli::Decompressor::new(&compressed[..], 4096);
    reader
        .read_to_end(&mut decompressed)
        .map_err(|e| format!("compress.unbrotli: {e}"))?;
    String::from_utf8(decompressed)
        .map(Value::String)
        .map_err(|e| format!("compress.unbrotli: invalid UTF-8: {e}"))
}
