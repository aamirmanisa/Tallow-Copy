//! Text embeddings via Candle (mock-by-default).
//!
//! The real BGE-small-en-v1.5 integration via `candle-transformers` is gated
//! behind the `real-ml` cargo feature (not yet enabled). By default we use a
//! deterministic mock that produces 384-dim vectors derived from a stable
//! hash of the input text. This makes tests reproducible and lets the rest
//! of the ML pipeline (vector store, matcher, reranker) be developed and
//! tested without committing ~150MB of model weights.

use std::path::PathBuf;

use super::MlError;

/// Default BGE-small-en-v1.5 embedding dimension.
pub const DEFAULT_DIM: usize = 384;

/// Where to run inference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceChoice {
    Cpu,
    Cuda(usize),
    Metal,
}

/// Configuration for loading a real embedding model.
#[derive(Debug, Clone)]
pub struct EmbeddingConfig {
    pub model_path: PathBuf,
    pub device: DeviceChoice,
    pub batch_size: usize,
    pub max_seq_len: usize,
}

impl Default for EmbeddingConfig {
    fn default() -> Self {
        Self {
            model_path: PathBuf::from("models/bge-small-en-v1.5"),
            device: DeviceChoice::Cpu,
            batch_size: 32,
            max_seq_len: 512,
        }
    }
}

/// An embedding engine. May be backed by a real model or a deterministic mock.
pub struct EmbeddingEngine {
    real: bool,
    dim: usize,
    #[allow(dead_code)]
    device: DeviceChoice,
}

impl EmbeddingEngine {
    /// Load BGE-small-en-v1.5 from `config.model_path`.
    ///
    /// Currently always falls back to mock mode unless the `real-ml` feature
    /// is enabled (which it is not in this crate yet). The signature is kept
    /// stable so callers don't need to change once real loading is wired in.
    pub fn new(config: EmbeddingConfig) -> Result<Self, MlError> {
        #[cfg(feature = "real-ml")]
        {
            // Placeholder for real candle-based BGE loading.
            return Err(MlError::ModelLoad(
                "real-ml feature enabled but loader not yet implemented".to_string(),
            ));
        }
        #[cfg(not(feature = "real-ml"))]
        {
            let _ = config;
            Ok(Self {
                real: false,
                dim: DEFAULT_DIM,
                device: DeviceChoice::Cpu,
            })
        }
    }

    /// Mock engine for tests — deterministic pseudo-embeddings of `dim`.
    pub fn mock(dim: usize) -> Self {
        Self {
            real: false,
            dim,
            device: DeviceChoice::Cpu,
        }
    }

    /// Embed a single text into a normalized vector.
    pub fn embed(&self, text: &str) -> Result<Vec<f32>, MlError> {
        let mut v = mock_embedding(text, self.dim);
        Self::normalize(&mut v);
        Ok(v)
    }

    /// Batch embed for throughput.
    pub fn embed_batch(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, MlError> {
        texts.iter().map(|t| self.embed(t)).collect()
    }

    /// L2-normalize a vector in place. Zero vectors are left untouched.
    pub fn normalize(vec: &mut [f32]) {
        let norm: f32 = vec.iter().map(|x| x * x).sum::<f32>().sqrt();
        if norm > 0.0 {
            for x in vec.iter_mut() {
                *x /= norm;
            }
        }
    }

    /// Cosine similarity between two equally-sized vectors.
    /// If both are pre-normalized, this is just the dot product.
    pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
        if a.len() != b.len() || a.is_empty() {
            return 0.0;
        }
        let mut dot = 0.0f32;
        let mut na = 0.0f32;
        let mut nb = 0.0f32;
        for i in 0..a.len() {
            dot += a[i] * b[i];
            na += a[i] * a[i];
            nb += b[i] * b[i];
        }
        let denom = na.sqrt() * nb.sqrt();
        if denom == 0.0 {
            0.0
        } else {
            dot / denom
        }
    }

    /// True if backed by a real loaded model.
    pub fn is_real(&self) -> bool {
        self.real
    }

    /// Embedding dimension.
    pub fn dim(&self) -> usize {
        self.dim
    }
}

/// Deterministic, content-aware mock embedding.
///
/// We tokenize on whitespace + punctuation and hash each token into a
/// fixed-dim bag-of-features vector. Tokens contribute weighted bumps so
/// that texts sharing tokens land near each other in cosine space.
fn mock_embedding(text: &str, dim: usize) -> Vec<f32> {
    let mut v = vec![0.0f32; dim];
    let lower = text.to_lowercase();

    // Token-level features.
    for tok in lower.split(|c: char| !c.is_alphanumeric()).filter(|s| !s.is_empty()) {
        let h = fnv1a(tok.as_bytes());
        let idx = (h as usize) % dim;
        v[idx] += 1.0;
        // Spread some signal to two more buckets to soften aliasing.
        let idx2 = ((h.wrapping_mul(2654435761)) as usize) % dim;
        v[idx2] += 0.5;
        let idx3 = ((h.wrapping_mul(40503)) as usize) % dim;
        v[idx3] += 0.25;
    }

    // Character-bigram features so even single tokens have richer signal.
    let bytes = lower.as_bytes();
    if bytes.len() >= 2 {
        for w in bytes.windows(2) {
            let h = fnv1a(w);
            let idx = (h as usize) % dim;
            v[idx] += 0.1;
        }
    }

    // Document-level salt so empty / unknown texts still differ slightly.
    let salt = fnv1a(text.as_bytes()) as usize % dim;
    v[salt] += 0.01;

    v
}

/// 64-bit FNV-1a hash. Stable across runs and platforms.
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mock_is_deterministic() {
        let e = EmbeddingEngine::mock(384);
        let a = e.embed("organic whole milk 1 gallon").unwrap();
        let b = e.embed("organic whole milk 1 gallon").unwrap();
        assert_eq!(a, b);
        assert_eq!(a.len(), 384);
    }

    #[test]
    fn mock_normalized() {
        let e = EmbeddingEngine::mock(384);
        let v = e.embed("hello world").unwrap();
        let norm: f32 = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-5);
    }

    #[test]
    fn similar_texts_have_higher_cosine() {
        let e = EmbeddingEngine::mock(384);
        let a = e.embed("organic whole milk gallon").unwrap();
        let b = e.embed("organic whole milk half gallon").unwrap();
        let c = e.embed("ferrari sports car red").unwrap();
        let sim_ab = EmbeddingEngine::cosine(&a, &b);
        let sim_ac = EmbeddingEngine::cosine(&a, &c);
        assert!(sim_ab > sim_ac, "{} should exceed {}", sim_ab, sim_ac);
    }

    #[test]
    fn cosine_self_is_one() {
        let e = EmbeddingEngine::mock(64);
        let v = e.embed("the quick brown fox").unwrap();
        let s = EmbeddingEngine::cosine(&v, &v);
        assert!((s - 1.0).abs() < 1e-5);
    }

    #[test]
    fn batch_matches_single() {
        let e = EmbeddingEngine::mock(128);
        let texts = ["alpha", "beta", "gamma"];
        let batch = e.embed_batch(&texts).unwrap();
        for (i, t) in texts.iter().enumerate() {
            assert_eq!(batch[i], e.embed(t).unwrap());
        }
    }

    #[test]
    fn is_real_false_by_default() {
        let e = EmbeddingEngine::mock(384);
        assert!(!e.is_real());
    }
}
