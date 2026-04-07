//! Future: full DBNet postprocessing.
//!
//! Will contain:
//! - Probability-map thresholding
//! - Contour finding (Suzuki-Abe / imageproc)
//! - Min-area rectangle computation
//! - Polygon offsetting (Vatti / clipper2) for `unclip_ratio`
//! - Box scoring against the prob map
//!
//! See `detector.rs` for the integration point.
