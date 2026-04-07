//! Implicit-feedback matrix factorization recommender (simple ALS-style).
//!
//! Trains user and item latent factors via alternating least squares on
//! confidence-weighted implicit feedback. Falls back to content-based
//! recommendation via product embeddings on cold start.

use std::collections::HashMap;

use crate::similarity::cosine_similarity;

/// A single user/product interaction. `weight` represents implicit
/// feedback strength (e.g. 1.0 = view, 3.0 = click, 5.0 = purchase).
#[derive(Debug, Clone, Copy)]
pub struct Interaction {
    pub user_id: i64,
    pub product_id: i64,
    pub weight: f32,
}

const FACTORS: usize = 16;
const ITERATIONS: usize = 8;
const REGULARIZATION: f32 = 0.05;
const LR: f32 = 0.02;

pub struct Recommender {
    user_factors: HashMap<i64, Vec<f32>>,
    item_factors: HashMap<i64, Vec<f32>>,
    /// Optional content-based fallback embeddings keyed by product id.
    content_embeddings: HashMap<i64, Vec<f32>>,
}

impl Default for Recommender {
    fn default() -> Self {
        Self::new()
    }
}

impl Recommender {
    pub fn new() -> Self {
        Self {
            user_factors: HashMap::new(),
            item_factors: HashMap::new(),
            content_embeddings: HashMap::new(),
        }
    }

    /// Provide content-based product embeddings used as a cold-start
    /// fallback for unknown users.
    pub fn set_content_embeddings(&mut self, embs: HashMap<i64, Vec<f32>>) {
        self.content_embeddings = embs;
    }

    fn init_vec(seed: u64) -> Vec<f32> {
        // Tiny LCG so tests are deterministic and we don't pull rand.
        let mut s = seed.wrapping_mul(2862933555777941757).wrapping_add(3037000493);
        (0..FACTORS)
            .map(|_| {
                s = s.wrapping_mul(2862933555777941757).wrapping_add(3037000493);
                ((s >> 32) as i32 as f32 / i32::MAX as f32) * 0.1
            })
            .collect()
    }

    /// Trains the model on a list of interactions via simple SGD.
    /// (A real production system would use a proper ALS implementation.)
    pub fn train(&mut self, interactions: &[Interaction]) {
        for inter in interactions {
            self.user_factors
                .entry(inter.user_id)
                .or_insert_with(|| Self::init_vec(inter.user_id as u64 ^ 0xA1));
            self.item_factors
                .entry(inter.product_id)
                .or_insert_with(|| Self::init_vec(inter.product_id as u64 ^ 0xB2));
        }

        for _ in 0..ITERATIONS {
            for inter in interactions {
                let target = inter.weight;
                let u = self.user_factors.get(&inter.user_id).unwrap().clone();
                let v = self.item_factors.get(&inter.product_id).unwrap().clone();
                let pred: f32 = u.iter().zip(v.iter()).map(|(a, b)| a * b).sum();
                let err = target - pred;

                let new_u: Vec<f32> = u
                    .iter()
                    .zip(v.iter())
                    .map(|(uu, vv)| uu + LR * (err * vv - REGULARIZATION * uu))
                    .collect();
                let new_v: Vec<f32> = v
                    .iter()
                    .zip(u.iter())
                    .map(|(vv, uu)| vv + LR * (err * uu - REGULARIZATION * vv))
                    .collect();

                self.user_factors.insert(inter.user_id, new_u);
                self.item_factors.insert(inter.product_id, new_v);
            }
        }
    }

    fn dot(a: &[f32], b: &[f32]) -> f32 {
        a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
    }

    /// Returns the top-K recommended `(product_id, score)` for a user.
    /// Falls back to content-based recommendation if the user is unknown.
    pub fn recommend(&self, user_id: i64, k: usize) -> Vec<(i64, f32)> {
        if let Some(uv) = self.user_factors.get(&user_id) {
            let mut scored: Vec<(i64, f32)> = self
                .item_factors
                .iter()
                .map(|(id, iv)| (*id, Self::dot(uv, iv)))
                .collect();
            scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            scored.truncate(k);
            return scored;
        }

        // Cold start fallback: average all known content embeddings,
        // then return the items most similar to that "average user".
        if self.content_embeddings.is_empty() {
            return vec![];
        }
        let dim = self.content_embeddings.values().next().unwrap().len();
        let mut centroid = vec![0.0f32; dim];
        for v in self.content_embeddings.values() {
            for (i, x) in v.iter().enumerate() {
                centroid[i] += *x;
            }
        }
        let n = self.content_embeddings.len() as f32;
        for x in centroid.iter_mut() {
            *x /= n;
        }
        let mut scored: Vec<(i64, f32)> = self
            .content_embeddings
            .iter()
            .map(|(id, v)| (*id, cosine_similarity(&centroid, v)))
            .collect();
        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        scored.truncate(k);
        scored
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cold_start_fallback() {
        let mut r = Recommender::new();
        let mut content = HashMap::new();
        content.insert(1, vec![1.0, 0.0]);
        content.insert(2, vec![0.9, 0.1]);
        content.insert(3, vec![-1.0, 0.0]);
        r.set_content_embeddings(content);
        let recs = r.recommend(999, 2);
        assert_eq!(recs.len(), 2);
    }

    #[test]
    fn empty_when_no_data() {
        let r = Recommender::new();
        assert!(r.recommend(1, 5).is_empty());
    }

    #[test]
    fn trains_and_recommends() {
        let mut r = Recommender::new();
        let inters = vec![
            Interaction { user_id: 1, product_id: 100, weight: 5.0 },
            Interaction { user_id: 1, product_id: 101, weight: 3.0 },
            Interaction { user_id: 2, product_id: 100, weight: 1.0 },
            Interaction { user_id: 2, product_id: 102, weight: 5.0 },
        ];
        r.train(&inters);
        let recs = r.recommend(1, 2);
        assert_eq!(recs.len(), 2);
    }
}
