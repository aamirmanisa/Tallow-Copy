//! ML-powered product matching using BGE embeddings + cosine similarity.

use anyhow::Result;

use crate::embeddings::BgeEmbedder;
use crate::similarity::cosine_similarity;
use crate::vector_store::VectorStore;

#[derive(Debug, Clone)]
pub struct Product {
    pub id: i64,
    pub name: String,
    pub brand: String,
    pub size: String,
}

#[derive(Debug, Clone)]
pub struct MatchCandidate {
    pub product_id: i64,
    pub similarity: f32,
    pub method: String,
}

pub struct MlProductMatcher {
    embedder: BgeEmbedder,
    index: VectorStore,
}

impl MlProductMatcher {
    pub fn new() -> Result<Self> {
        Ok(Self {
            embedder: BgeEmbedder::new()?,
            index: VectorStore::new(),
        })
    }

    /// Used in tests / when an embedder is supplied externally.
    pub fn with_embedder(embedder: BgeEmbedder) -> Self {
        Self {
            embedder,
            index: VectorStore::new(),
        }
    }

    fn product_text(p: &Product) -> String {
        format!("{}|{}|{}", p.name, p.brand, p.size)
    }

    /// Embeds and indexes all provided products.
    pub fn index_products(&mut self, products: &[Product]) -> Result<()> {
        if products.is_empty() {
            return Ok(());
        }
        let texts: Vec<String> = products.iter().map(Self::product_text).collect();
        let vectors = self.embedder.embed_batch(&texts)?;
        for (p, v) in products.iter().zip(vectors.into_iter()) {
            self.index.add(p.id, v)?;
        }
        Ok(())
    }

    /// Returns up to `top_k` matching products ranked by cosine similarity.
    pub fn find_matches(&self, query: &str, top_k: usize) -> Result<Vec<MatchCandidate>> {
        let q = self.embedder.embed(query)?;
        let hits = self.index.search(&q, top_k);
        Ok(hits
            .into_iter()
            .map(|(id, score)| MatchCandidate {
                product_id: id,
                similarity: score,
                method: "bge-cosine".to_string(),
            })
            .collect())
    }

    /// Pairwise similarity score between two products in [0, 1].
    pub fn score_match(&self, a: &Product, b: &Product) -> Result<f64> {
        let texts = vec![Self::product_text(a), Self::product_text(b)];
        let vecs = self.embedder.embed_batch(&texts)?;
        let sim = cosine_similarity(&vecs[0], &vecs[1]);
        // Map cosine [-1,1] -> [0,1].
        Ok(((sim + 1.0) / 2.0) as f64)
    }
}
