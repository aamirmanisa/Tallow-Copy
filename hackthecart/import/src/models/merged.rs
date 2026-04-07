//! Canonical merged product representation.

#[derive(Debug, Clone, Default)]
pub struct MergedProduct {
    pub canonical_id: String,
    pub upc: Option<String>,
    pub gtin: Option<String>,
    pub name: String,
    pub brand: Option<String>,
    pub manufacturer: Option<String>,
    pub category: Option<String>,
    pub size_value: Option<f64>,
    pub size_unit: Option<String>,
    pub pack_count: Option<i64>,
    pub image_url: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Default, Clone)]
pub struct MergeStats {
    pub usda_only: u64,
    pub off_only: u64,
    pub merged: u64,
    pub conflicts: u64,
}

impl MergeStats {
    pub fn print(&self) {
        println!(
            "[merge] usda_only={} off_only={} merged={} conflicts={}",
            self.usda_only, self.off_only, self.merged, self.conflicts
        );
    }
}
