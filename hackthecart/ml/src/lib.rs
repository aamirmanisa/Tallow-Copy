//! hackthecart-ml: ML foundation modules for HackTheCart
//!
//! Provides text embeddings (BGE), vector similarity, vector storage,
//! product matching, alert ranking, recommendations, and shrinkflation
//! detection.

pub mod alert_ranker;
pub mod embeddings;
pub mod product_matcher;
pub mod recommender;
pub mod shrinkflation_detector;
pub mod similarity;
pub mod vector_store;

pub use alert_ranker::{Alert, AlertRanker, UserPreferences};
pub use embeddings::BgeEmbedder;
pub use product_matcher::{MatchCandidate, MlProductMatcher, Product};
pub use recommender::{Interaction, Recommender};
pub use shrinkflation_detector::{ShrinkflationDetector, ShrinkflationEvent, SizePricePoint};
pub use similarity::{cosine_similarity, euclidean_distance, top_k_similar};
pub use vector_store::VectorStore;
