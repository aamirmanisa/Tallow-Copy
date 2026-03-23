use serde::Serialize;
use specta::Type;

#[allow(dead_code)]
#[derive(Serialize, Clone, Type)]
#[serde(tag = "type")]
pub enum CopyProgress {
    Scanning {
        files_found: u32,
    },
    Copying {
        file: String,
        bytes_done: u64,
        bytes_total: u64,
        percent: f64,
    },
    Verifying {
        file: String,
    },
    Complete {
        files_copied: u32,
        bytes_total: u64,
        elapsed_ms: u64,
    },
    Error {
        message: String,
    },
}

#[allow(dead_code)]
#[derive(Serialize, Clone, Type)]
#[serde(tag = "type")]
pub enum SyncProgress {
    Scanning {
        path: String,
    },
    Comparing {
        files_checked: u32,
    },
    Syncing {
        file: String,
        bytes_done: u64,
        bytes_total: u64,
    },
    Complete {
        files_synced: u32,
        files_skipped: u32,
        elapsed_ms: u64,
    },
    Error {
        message: String,
    },
}
