//! Simple in-memory vector store. Production deployments use pgvector,
//! but this preserves the same interface for testing and local use.

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::similarity::cosine_similarity;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry {
    id: i64,
    vector: Vec<f32>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct VectorStore {
    entries: Vec<Entry>,
    dim: Option<usize>,
}

impl VectorStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds (or replaces) a vector by id.
    pub fn add(&mut self, id: i64, vector: Vec<f32>) -> Result<()> {
        if let Some(d) = self.dim {
            if vector.len() != d {
                return Err(anyhow!(
                    "dimension mismatch: store={d} provided={}",
                    vector.len()
                ));
            }
        } else {
            self.dim = Some(vector.len());
        }

        if let Some(slot) = self.entries.iter_mut().find(|e| e.id == id) {
            slot.vector = vector;
        } else {
            self.entries.push(Entry { id, vector });
        }
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns the top-K most similar (by cosine similarity) `(id, score)`.
    pub fn search(&self, query: &[f32], top_k: usize) -> Vec<(i64, f32)> {
        let mut scored: Vec<(i64, f32)> = self
            .entries
            .iter()
            .map(|e| (e.id, cosine_similarity(query, &e.vector)))
            .collect();
        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        scored.truncate(top_k);
        scored
    }

    pub fn save_to_disk<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        let json = serde_json::to_vec(self)?;
        std::fs::write(path, json)?;
        Ok(())
    }

    pub fn load_from_disk<P: AsRef<Path>>(path: P) -> Result<Self> {
        let bytes = std::fs::read(path)?;
        let store = serde_json::from_slice(&bytes)?;
        Ok(store)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_and_search() {
        let mut s = VectorStore::new();
        s.add(1, vec![1.0, 0.0]).unwrap();
        s.add(2, vec![0.0, 1.0]).unwrap();
        s.add(3, vec![1.0, 1.0]).unwrap();
        let r = s.search(&[1.0, 0.0], 2);
        assert_eq!(r[0].0, 1);
    }

    #[test]
    fn dim_enforced() {
        let mut s = VectorStore::new();
        s.add(1, vec![1.0, 0.0]).unwrap();
        assert!(s.add(2, vec![1.0, 0.0, 0.0]).is_err());
    }
}
