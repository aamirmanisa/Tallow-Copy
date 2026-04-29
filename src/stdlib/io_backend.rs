//! Platform-accelerated I/O backend abstraction.
//!
//! Auto-detects the best available I/O mechanism:
//! - io_uring on Linux 5.6+ with `io-uring-backend` feature
//! - Overlapped I/O + IOCP on Windows
//! - std::io thread-pool fallback everywhere else
//!
//! Provides synchronous `read_file_sync` / `write_file_sync` that dispatch
//! to the appropriate backend, abstracting over platform-specific async runtimes.

use std::path::Path;

// ── Backend enum ────────────────────────────────────────────────────────

/// The active platform I/O backend.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IoBackend {
    /// io_uring on Linux kernel >= 5.6 with feature flag enabled.
    Uring,
    /// Windows Overlapped I/O + IOCP completion ports.
    Iocp,
    /// std::io thread-pool fallback (current behavior, always available).
    ThreadPool,
}

// ── Detection ────────────────────────────────────────────────────────────

/// Auto-detect the best available I/O backend for this platform.
///
/// - Linux + `io-uring-backend` feature + kernel >= 5.6 → `IoBackend::Uring`
/// - Windows → `IoBackend::Iocp`
/// - All other → `IoBackend::ThreadPool`
pub fn detect_backend() -> IoBackend {
    todo!("detect_backend not yet implemented")
}

/// Return a human-readable name for the given backend.
pub fn backend_name(backend: &IoBackend) -> &'static str {
    let _ = backend;
    todo!("backend_name not yet implemented")
}

// ── Synchronous read/write dispatch ─────────────────────────────────────

/// Read the entire contents of a file using the given backend.
pub fn read_file_sync(path: &Path, backend: IoBackend) -> Result<Vec<u8>, String> {
    let _ = (path, backend);
    todo!("read_file_sync not yet implemented")
}

/// Write data to a file (creating or truncating) using the given backend.
pub fn write_file_sync(path: &Path, data: &[u8], backend: IoBackend) -> Result<(), String> {
    let _ = (path, data, backend);
    todo!("write_file_sync not yet implemented")
}

// ── Tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_backend_returns_valid_variant() {
        let backend = detect_backend();
        // Must be one of the three known variants
        match backend {
            IoBackend::Uring | IoBackend::Iocp | IoBackend::ThreadPool => {}
        }
    }

    #[test]
    fn test_backend_name_matches_variant() {
        assert_eq!(backend_name(&IoBackend::Uring), "io_uring");
        assert_eq!(backend_name(&IoBackend::Iocp), "iocp");
        assert_eq!(backend_name(&IoBackend::ThreadPool), "thread_pool");
    }

    #[test]
    fn test_read_write_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("roundtrip.bin");
        let data = b"Tallow I/O backend roundtrip test data\n";

        let backend = detect_backend();

        // Write
        write_file_sync(&path, data, backend).unwrap();

        // Read back
        let read_back = read_file_sync(&path, backend).unwrap();

        assert_eq!(read_back, data);
    }

    #[test]
    fn test_read_nonexistent_file() {
        let path = std::path::Path::new("__nonexistent_io_backend_test_file__.bin");
        let backend = detect_backend();
        let result = read_file_sync(path, backend);
        assert!(result.is_err(), "reading nonexistent file should return Err");
    }

    #[test]
    fn test_write_creates_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new_file.bin");
        let data = b"new file created by io_backend";
        let backend = detect_backend();

        // File should not exist yet
        assert!(!path.exists());

        write_file_sync(&path, data, backend).unwrap();

        // File should now exist
        assert!(path.exists());

        // Content should match
        let contents = std::fs::read(&path).unwrap();
        assert_eq!(contents, data);
    }
}
