//! Platform-accelerated I/O backend abstraction.
//!
//! Auto-detects the best available I/O mechanism:
//! - io_uring on Linux 5.6+ with `io-uring-backend` feature
//! - Overlapped I/O + IOCP on Windows (stub: delegates to std::fs for now)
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
///
/// Logs the selected backend to stderr on first call.
pub fn detect_backend() -> IoBackend {
    let backend = detect_backend_impl();
    // Log the detected backend to stderr for observability
    eprintln!("tallow: I/O backend: {}", backend_name(&backend));
    backend
}

/// Internal detection without logging (avoids duplicate log lines on repeat calls).
#[allow(unreachable_code)]
fn detect_backend_impl() -> IoBackend {
    #[cfg(all(target_os = "linux", feature = "io-uring-backend"))]
    {
        if crate::runtime::io_uring_runtime::is_available() {
            return IoBackend::Uring;
        }
    }

    #[cfg(target_os = "windows")]
    {
        return IoBackend::Iocp;
    }

    // Fallback for macOS, other Unix, or Linux without io_uring
    IoBackend::ThreadPool
}

/// Return a human-readable name for the given backend.
pub fn backend_name(backend: &IoBackend) -> &'static str {
    match backend {
        IoBackend::Uring => "io_uring",
        IoBackend::Iocp => "iocp",
        IoBackend::ThreadPool => "thread_pool",
    }
}

// ── Synchronous read/write dispatch ─────────────────────────────────────

/// Read the entire contents of a file using the given backend.
///
/// On Linux with io_uring backend, bridges the async io_uring runtime through
/// a one-shot tokio runtime. On Windows, delegates to std::fs (IOCP stub).
/// Falls back to std::fs::read on ThreadPool and unsupported platforms.
pub fn read_file_sync(path: &Path, backend: IoBackend) -> Result<Vec<u8>, String> {
    match backend {
        #[cfg(all(target_os = "linux", feature = "io-uring-backend"))]
        IoBackend::Uring => read_via_uring(path),

        #[cfg(target_os = "windows")]
        IoBackend::Iocp => read_via_iocp_stub(path),

        IoBackend::ThreadPool
        | _ => {
            // Fallback: standard synchronous I/O
            std::fs::read(path)
                .map_err(|e| format!("read {}: {e}", path.display()))
        }
    }
}

/// Write data to a file (creating or truncating) using the given backend.
///
/// See `read_file_sync` for backend dispatch details.
pub fn write_file_sync(path: &Path, data: &[u8], backend: IoBackend) -> Result<(), String> {
    match backend {
        #[cfg(all(target_os = "linux", feature = "io-uring-backend"))]
        IoBackend::Uring => write_via_uring(path, data),

        #[cfg(target_os = "windows")]
        IoBackend::Iocp => write_via_iocp_stub(path, data),

        IoBackend::ThreadPool
        | _ => {
            // Fallback: standard synchronous I/O
            std::fs::write(path, data)
                .map_err(|e| format!("write {}: {e}", path.display()))
        }
    }
}

// ── io_uring bridge (Linux + feature gate) ───────────────────────────────

/// Bridge synchronous call to the async io_uring `read_file` using a
/// one-shot tokio runtime. The io_uring functions internally use
/// spawn_blocking, so a minimal single-threaded runtime is sufficient.
#[cfg(all(target_os = "linux", feature = "io-uring-backend"))]
fn read_via_uring(path: &Path) -> Result<Vec<u8>, String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .map_err(|e| format!("io_backend: cannot create tokio runtime: {e}"))?;

    rt.block_on(crate::runtime::io_uring_runtime::read_file(path))
}

/// Bridge synchronous call to the async io_uring `write_file`.
#[cfg(all(target_os = "linux", feature = "io-uring-backend"))]
fn write_via_uring(path: &Path, data: &[u8]) -> Result<(), String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .map_err(|e| format!("io_backend: cannot create tokio runtime: {e}"))?;

    rt.block_on(crate::runtime::io_uring_runtime::write_file(path, data))
}

// ── IOCP stub (Windows) ──────────────────────────────────────────────────

/// Stub: delegates to std::fs for now. Real IOCP + Overlapped I/O
/// implementation is planned for a follow-up task.
#[cfg(target_os = "windows")]
fn read_via_iocp_stub(path: &Path) -> Result<Vec<u8>, String> {
    // TODO: IOCP implementation — use Overlapped I/O with completion ports
    std::fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))
}

/// Stub: delegates to std::fs for now.
#[cfg(target_os = "windows")]
fn write_via_iocp_stub(path: &Path, data: &[u8]) -> Result<(), String> {
    // TODO: IOCP implementation — use Overlapped I/O with completion ports
    std::fs::write(path, data).map_err(|e| format!("write {}: {e}", path.display()))
}

// ── Tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_backend_returns_valid_variant() {
        let backend = detect_backend_impl();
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

        let backend = detect_backend_impl();

        // Write
        write_file_sync(&path, data, backend).unwrap();

        // Read back
        let read_back = read_file_sync(&path, backend).unwrap();

        assert_eq!(read_back, data);
    }

    #[test]
    fn test_read_nonexistent_file() {
        let path = std::path::Path::new("__nonexistent_io_backend_test_file__.bin");
        let backend = detect_backend_impl();
        let result = read_file_sync(path, backend);
        assert!(result.is_err(), "reading nonexistent file should return Err");
    }

    #[test]
    fn test_write_creates_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new_file.bin");
        let data = b"new file created by io_backend";
        let backend = detect_backend_impl();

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
