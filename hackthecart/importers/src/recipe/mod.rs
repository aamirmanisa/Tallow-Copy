//! Recipe extraction pipeline: Common Crawl WAT -> JSON-LD -> normalized rows.

pub mod extractor;
pub mod ingredient_matcher;
pub mod store;
pub mod wat_reader;

pub use extractor::{ExtractedRecipe, NutritionInfo, RawIngredient, RecipeExtractor};
