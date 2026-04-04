//! io_uring runtime wrapper with tokio fallback.
//!
//! Provides an abstraction layer for asynchronous file I/O that can be
//! backed by io_uring on supported Linux kernels, falling back to tokio's
//! standard async I/O on other platforms. Currently delegates all operations
//! to tokio — the abstraction point allows swapping in real io_uring later.

use std::path::Path;

/// Check whether io_uring is available on the current platform.
///
/// Returns `true` on Linux with the `io-uring-backend` feature enabled and
/// a kernel version >= 5.6. Returns `false` on all other platforms.
pub fn is_available() -> bool {
    #[cfg(all(target_os = "linux", feature = "io-uring-backend"))]
    {
        if let Some(available) = check_kernel_version() {
            return available;
        }
    }
    false
}

/// Parse kernel version from `uname -r` output and check >= 5.6.
#[cfg(all(target_os = "linux", feature = "io-uring-backend"))]
fn check_kernel_version() -> Option<bool> {
    let output = std::process::Command::new("uname")
        .arg("-r")
        .output()
        .ok()?;
    let release = String::from_utf8_lossy(&output.stdout);
    let version_str = release.trim();
    // Kernel release looks like "5.15.0-generic" — take major.minor
    let mut parts = version_str.split(|c: char| !c.is_ascii_digit());
    let major: u32 = parts.next()?.parse().ok()?;
    let minor: u32 = parts.next()?.parse().ok()?;
    Some(major > 5 || (major == 5 && minor >= 6))
}

/// Returns the name of the active I/O backend.
///
/// Returns `"io_uring"` if io_uring is available on this system,
/// otherwise returns `"epoll"`.
pub fn backend_name() -> &'static str {
    if is_available() {
        "io_uring"
    } else {
        "epoll"
    }
}

/// Read the entire contents of a file asynchronously.
///
/// Currently delegates to `tokio::fs::read`. When real io_uring support is
/// wired in, this will use io_uring's `IORING_OP_READ` for zero-copy reads.
pub async fn read_file(path: &Path) -> Result<Vec<u8>, String> {
    tokio::fs::read(path)
        .await
        .map_err(|e| format!("read_file failed: {e}"))
}

/// Write data to a file asynchronously, creating or truncating it.
///
/// Currently delegates to `tokio::fs::write`.
pub async fn write_file(path: &Path, data: &[u8]) -> Result<(), String> {
    tokio::fs::write(path, data)
        .await
        .map_err(|e| format!("write_file failed: {e}"))
}

/// Append data to a file asynchronously, creating it if it does not exist.
///
/// Currently delegates to tokio's `OpenOptions` with append mode.
pub async fn append_file(path: &Path, data: &[u8]) -> Result<(), String> {
    use tokio::io::AsyncWriteExt;

    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .await
        .map_err(|e| format!("append_file open failed: {e}"))?;

    file.write_all(data)
        .await
        .map_err(|e| format!("append_file write failed: {e}"))?;

    file.flush()
        .await
        .map_err(|e| format!("append_file flush failed: {e}"))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_name_returns_string() {
        let name = backend_name();
        assert!(
            name == "io_uring" || name == "epoll",
            "unexpected backend name: {name}"
        );
    }

    #[test]
    fn is_available_returns_bool() {
        // Just call it — must not panic.
        let _available: bool = is_available();
    }

    #[tokio::test]
    async fn write_and_read_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.txt");
        let content = b"hello io_uring";

        write_file(&path, content).await.unwrap();
        let read_back = read_file(&path).await.unwrap();

        assert_eq!(read_back, content);
    }

    #[tokio::test]
    async fn append_file_creates_and_appends() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("append.txt");

        append_file(&path, b"line one\n").await.unwrap();
        append_file(&path, b"line two\n").await.unwrap();

        let contents = read_file(&path).await.unwrap();
        assert_eq!(contents, b"line one\nline two\n");
    }
}
