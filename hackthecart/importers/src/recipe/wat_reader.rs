//! Streaming reader for Common Crawl WAT/WARC files.
//!
//! WAT files are gzip-compressed WARC archives whose payloads are JSON
//! metadata blobs describing crawled HTTP responses. We're interested in
//! responses whose extracted HEAD metadata mentions Schema.org Recipe
//! JSON-LD. The actual JSON-LD is embedded in the WAT payload under
//! `Envelope.Payload-Metadata.HTTP-Response-Metadata.HTML-Metadata.JSON-LD`
//! (Common Crawl's WAT layout).
//!
//! For maximum portability we implement a minimal streaming WARC reader
//! over a `BufRead` rather than relying on the full `warc` crate API,
//! which has shifted between versions. Each record is parsed as:
//!
//! ```text
//! WARC/1.0\r\n
//! Header: value\r\n
//! ...\r\n
//! \r\n
//! <Content-Length bytes of body>\r\n
//! \r\n
//! ```

use anyhow::{anyhow, Result};
use flate2::bufread::MultiGzDecoder;
use serde_json::Value;
use std::fs::File;
use std::io::{BufRead, BufReader, Read as _};
use std::path::Path;

use super::extractor::{ExtractedRecipe, RecipeExtractor};

pub struct WatRecord {
    pub target_uri: Option<String>,
    pub payload: Vec<u8>,
}

pub struct WatReader<R: BufRead> {
    inner: R,
}

impl WatReader<BufReader<MultiGzDecoder<BufReader<File>>>> {
    /// Open a `.warc.gz` / `.wat.gz` file from disk.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let f = File::open(path)?;
        let dec = MultiGzDecoder::new(BufReader::new(f));
        Ok(Self { inner: BufReader::new(dec) })
    }
}

impl<R: BufRead> WatReader<R> {
    pub fn from_reader(r: R) -> Self {
        Self { inner: r }
    }

    /// Read the next WARC record. Returns `Ok(None)` at EOF.
    pub fn next_record(&mut self) -> Result<Option<WatRecord>> {
        // Skip blank lines until we hit a WARC version line.
        let mut version = String::new();
        loop {
            version.clear();
            let n = self.inner.read_line(&mut version)?;
            if n == 0 {
                return Ok(None);
            }
            let t = version.trim();
            if t.is_empty() {
                continue;
            }
            if !t.starts_with("WARC/") {
                return Err(anyhow!("expected WARC version line, got: {t}"));
            }
            break;
        }

        // Headers
        let mut content_length: usize = 0;
        let mut target_uri: Option<String> = None;
        let mut warc_type: Option<String> = None;
        loop {
            let mut line = String::new();
            let n = self.inner.read_line(&mut line)?;
            if n == 0 {
                break;
            }
            let t = line.trim_end_matches(['\r', '\n']);
            if t.is_empty() {
                break;
            }
            if let Some((k, v)) = t.split_once(':') {
                let k = k.trim().to_ascii_lowercase();
                let v = v.trim().to_string();
                match k.as_str() {
                    "content-length" => content_length = v.parse().unwrap_or(0),
                    "warc-target-uri" => target_uri = Some(v),
                    "warc-type" => warc_type = Some(v),
                    _ => {}
                }
            }
        }

        let mut payload = vec![0u8; content_length];
        self.inner.read_exact(&mut payload)?;

        // Trailing CRLF CRLF after each record.
        let mut trailer = [0u8; 4];
        let _ = self.inner.read(&mut trailer);

        // Skip non-metadata records by emitting empty payloads — caller filters.
        if warc_type.as_deref() != Some("metadata") && warc_type.as_deref() != Some("response") {
            return Ok(Some(WatRecord { target_uri, payload: Vec::new() }));
        }

        Ok(Some(WatRecord { target_uri, payload }))
    }

    /// Iterate the file and yield extracted recipes from any record whose
    /// WAT payload contains Schema.org Recipe JSON-LD.
    pub fn extract_recipes(&mut self) -> Result<Vec<ExtractedRecipe>> {
        let mut out = Vec::new();
        while let Some(rec) = self.next_record()? {
            if rec.payload.is_empty() {
                continue;
            }
            // Cheap pre-filter: skip records that don't look like recipes.
            if !memmem(&rec.payload, b"\"Recipe\"") {
                continue;
            }
            let v: Value = match serde_json::from_slice(&rec.payload) {
                Ok(v) => v,
                Err(_) => continue,
            };
            // WAT layout: walk to JSON-LD blobs.
            for jsonld in find_jsonld_blobs(&v) {
                let mut recipes = RecipeExtractor::from_jsonld(&jsonld);
                if let Some(uri) = rec.target_uri.as_deref() {
                    for r in &mut recipes {
                        if r.source_url.is_empty() {
                            r.source_url = uri.to_string();
                        }
                    }
                }
                out.extend(recipes);
            }
        }
        Ok(out)
    }
}

fn memmem(hay: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || needle.len() > hay.len() {
        return false;
    }
    hay.windows(needle.len()).any(|w| w == needle)
}

/// Walk a parsed WAT JSON tree and collect every JSON-LD value found
/// under any "JSON-LD" key (Common Crawl emits these as already-parsed
/// arrays of objects, but some shards stringify them).
fn find_jsonld_blobs(v: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    walk(v, &mut out);
    out
}

fn walk(v: &Value, out: &mut Vec<Value>) {
    match v {
        Value::Object(m) => {
            for (k, child) in m {
                if k == "JSON-LD" || k == "json-ld" {
                    match child {
                        Value::String(s) => {
                            if let Ok(parsed) = serde_json::from_str::<Value>(s) {
                                out.push(parsed);
                            }
                        }
                        other => out.push(other.clone()),
                    }
                } else {
                    walk(child, out);
                }
            }
        }
        Value::Array(arr) => {
            for x in arr {
                walk(x, out);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_jsonld_in_wat_layout() {
        let wat = serde_json::json!({
            "Envelope": {
                "Payload-Metadata": {
                    "HTTP-Response-Metadata": {
                        "HTML-Metadata": {
                            "JSON-LD": [{
                                "@type": "Recipe",
                                "name": "Test"
                            }]
                        }
                    }
                }
            }
        });
        let blobs = find_jsonld_blobs(&wat);
        assert_eq!(blobs.len(), 1);
        let recipes = RecipeExtractor::from_jsonld(&blobs[0]);
        assert_eq!(recipes.len(), 1);
        assert_eq!(recipes[0].name, "Test");
    }
}
