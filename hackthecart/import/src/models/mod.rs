//! DTOs for source datasets.

pub mod usda;
pub mod off;
pub mod merged;

/// Stats reported by every importer.
#[derive(Debug, Default, Clone)]
pub struct ImportStats {
    pub rows_read: u64,
    pub rows_inserted: u64,
    pub rows_skipped: u64,
    pub rows_failed: u64,
    pub duration_seconds: f64,
}

impl ImportStats {
    pub fn print(&self, label: &str) {
        println!(
            "[{}] read={} inserted={} skipped={} failed={} duration={:.2}s",
            label, self.rows_read, self.rows_inserted, self.rows_skipped, self.rows_failed, self.duration_seconds
        );
    }
}
